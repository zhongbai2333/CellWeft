//! The host keeps its existing single-ticket clock. Queued closures are
//! dormant until promoted. Only a matching active ticket can publish data.
use super::*;
use crate::{Background, Outcome, TaskRecord, TaskToken};

impl Session {
    /// Maximum accepted unfinished plans, including the running one, and
    /// number of finished background records to retain in memory. Use zero
    /// records for sensitive operations. No queue state enters Document.
    pub fn task_limits(mut self, outstanding: usize, records: usize) -> Self {
        self.task_limit = outstanding.clamp(1, 256);
        self.record_limit = records.min(256);
        self.records.truncate(self.record_limit);
        self
    }
    /// Active first, followed by queued plans in execution order.
    pub fn tasks(&self) -> impl Iterator<Item = &Progress> {
        self.progress()
            .into_iter()
            .chain(self.queue.iter().map(|job| &job.info))
    }
    /// Inspect a key locally without exposing it in serialized views.
    pub fn task_key(&self, ticket: Ticket) -> Option<&str> {
        self.job
            .iter()
            .chain(self.queue.iter())
            .find(|j| j.info.ticket == ticket)?
            .key
            .as_deref()
    }
    pub fn pending(&self, key: &str) -> bool {
        self.job
            .iter()
            .chain(self.queue.iter())
            .any(|j| j.key.as_deref() == Some(key))
    }
    pub fn queued(&self) -> usize {
        self.queue.len()
    }
    pub fn task_records(&self) -> &VecDeque<TaskRecord> {
        &self.records
    }
    pub fn background_running(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.background)
    }
    pub fn has_task_center(&self) -> bool {
        self.background_running() || !self.records.is_empty()
    }

    pub(crate) fn button_blocked(&self, _id: &str) -> bool {
        #[cfg(feature = "components")]
        if self.components.commands.contains_key(_id) {
            return false;
        }
        self.job.as_ref().is_some_and(|j| !j.background)
    }

    /// A token for a queued plan is valid for cancellation immediately, but
    /// is_current and report reject it until the worker gets its turn.
    pub fn enqueue(&mut self, task: Background) -> Result<TaskToken, Reject> {
        if self.job.as_ref().is_some_and(|j| !j.background)
            || self.tasks().count() >= self.task_limit
        {
            return Err(Reject::Busy);
        }
        if let Some(key) = &task.key {
            if !crate::valid_id(key) {
                return Err(Reject::InvalidField);
            }
            if self.pending(key) {
                return Err(Reject::Busy);
            }
        }
        let name = task.name.replace(char::is_control, " ");
        if name.trim().is_empty() {
            return Err(Reject::InvalidField);
        }
        self.serial = self.serial.checked_add(1).ok_or(Reject::Limit)?;
        let ticket = self.serial;
        let job = Job {
            info: Progress {
                ticket,
                name: name.clone(),
                percent: 0,
            },
            work: task.work,
            key: task.key,
            cancel: task.cancel,
            announced: 0,
            retry_source: None,
            background: true,
        };
        let msg = if self.job.is_none() {
            self.job = Some(job);
            format!("已开始 · {name}")
        } else {
            self.queue.push_back(job);
            format!("已排队 · {name}")
        };
        self.refresh_view();
        self.notify(msg, false);
        Ok(TaskToken {
            owner: self.token().clone(),
            ticket,
        })
    }
    /// A worker shared across sessions must supply both identity and ticket.
    pub fn cancel(&mut self, token: &TaskToken) -> Result<(), Reject> {
        if self.token() != &token.owner {
            return Err(Reject::Stale);
        }
        self.cancel_task(token.ticket)
    }
    pub(super) fn cancel_task(&mut self, ticket: Ticket) -> Result<(), Reject> {
        if self.progress().is_some_and(|p| p.ticket == ticket) {
            self.finish_task(Outcome::Cancelled, "任务已取消".into());
            return Ok(());
        }
        let index = self
            .queue
            .iter()
            .position(|j| j.info.ticket == ticket)
            .ok_or(Reject::Stale)?;
        let job = self.queue.remove(index).expect("position in queue");
        self.remember_task(&job, Outcome::Cancelled, "已取消排队");
        drop(job);
        self.refresh_view();
        self.notify("已取消排队", false);
        Ok(())
    }
    fn remember_task(&mut self, job: &Job, outcome: Outcome, text: &str) {
        if job.background && self.record_limit != 0 {
            let mut task = job.info.clone();
            if outcome == Outcome::Completed {
                task.percent = 100
            }
            self.records.push_front(TaskRecord {
                task,
                outcome,
                message: text.replace(char::is_control, " "),
            });
            self.records.truncate(self.record_limit);
        }
    }
    pub(super) fn finish_task(&mut self, outcome: Outcome, text: String) {
        let mut job = self.job.take().expect("verified active ticket");
        #[cfg(feature = "overlays")]
        if self
            .dialog
            .as_ref()
            .is_some_and(|d| d.kind == DialogKind::Splash && d.ticket == Some(job.info.ticket))
        {
            self.finish_splash();
        }
        if outcome != Outcome::Cancelled {
            job.cancel = None;
        }
        let background = job.background;
        self.remember_task(&job, outcome, &text);
        drop(job);
        self.job = self.queue.pop_front();
        self.refresh_view();
        // Preserve a foreground validation error while a background job
        // changes state. The terminal report is still in task history.
        if !background || self.task_notice || !self.notice.error || outcome == Outcome::Cancelled {
            self.notify(text, outcome == Outcome::Failed);
            self.task_notice = background;
        }
    }
    /// Request confirmation before a normal Quit while the host owns work
    /// outside CellWeft. Pass None when leaving is safe again. The warning
    /// is local to this session and does not affect Discard or saved data.
    /// The host remains responsible for shutting down its own workers.
    pub fn set_exit_warning(&mut self, warning: Option<&str>) {
        let text = warning.map(str::trim).filter(|s| !s.is_empty());
        if self.exit_warning.as_deref() == text {
            return;
        }
        let next = text.map(|s| s.replace(char::is_control, " "));
        if self.exit_warning == next {
            return;
        }
        self.exit_warning = next;
        if self
            .dialog
            .as_ref()
            .is_some_and(|d| d.kind == DialogKind::Quit)
        {
            // Never carry a destructive selection across changed consequences.
            self.dialog = Some(self.exit_confirmation(true));
            self.layout_changed();
        }
    }

    pub(super) fn exit_confirmation(&self, quit: bool) -> Dialog {
        let kind = if quit {
            DialogKind::Quit
        } else {
            DialogKind::Discard
        };
        let mut confirm = Entry::confirmation(quit);
        let mut stay = Entry::new("继续编辑", "Esc", Intent::Back);
        let mut title = if quit {
            "放弃修改并退出？"
        } else {
            "放弃本次修改？"
        };
        let mut body = if self.background_running() {
            stay.label = "保留任务".into();
            title = if quit {
                "停止全部任务并退出？"
            } else {
                "停止全部任务并恢复？"
            };
            confirm.label = if quit {
                "停止并退出"
            } else {
                "停止并恢复"
            }
            .into();
            let mut text = if self.queued() == 0 {
                "将停止正在运行的 1 项任务。".to_owned()
            } else {
                format!(
                    "将停止正在运行的 1 项任务，并取消等待中的 {} 项。",
                    self.queued()
                )
            };
            if self.dirty() {
                text.push_str("未保存的修改会丢失。");
            }
            text
        } else if self.job.is_some() {
            "将取消正在运行的任务，并恢复上次保存的内容。".into()
        } else if self.dirty() {
            "将恢复上次保存的设置，此操作无法撤销。".into()
        } else if quit && self.exit_warning.is_some() {
            title = "确认退出？";
            stay.label = "继续使用".into();
            confirm.label = "确认退出".into();
            String::new()
        } else if quit {
            title = "退出应用？";
            stay.label = "留下".into();
            confirm.label = "退出".into();
            "任务已经结束，退出后清空本次记录。".into()
        } else {
            return Dialog::new(
                kind,
                "任务已经结束",
                "没有未保存的修改。",
                vec![Entry::new("返回", "Esc", Intent::Back)],
            );
        };
        if quit && let Some(warning) = &self.exit_warning {
            if !body.is_empty() {
                body.push(' ');
            }
            body.push_str(warning);
        }
        Dialog::new(kind, title, body, vec![stay, confirm])
    }
    fn task_summary(&self) -> String {
        if let Some(job) = self.progress() {
            format!("运行中 {}% · 等待 {} 项", job.percent, self.queued())
        } else {
            String::new()
        }
    }
    fn detail_summary(&self, ticket: Ticket) -> Option<String> {
        let (position, task) = self.tasks().enumerate().find(|(_, p)| p.ticket == ticket)?;
        let state = if position == 0 {
            format!("运行中 · {}%", task.percent)
        } else {
            format!("等待中 · 前面有 {position} 项")
        };
        Some(format!("{}\n{state} · 编号 {ticket}", task.name))
    }
    // Progress changes the summary, not the identity of an action that may
    // be under a pointer or being read by assistive technology.
    pub(super) fn update_task_summary(&mut self) {
        let Some(dialog) = self.dialog.as_ref() else {
            return;
        };
        let body = match dialog.kind {
            DialogKind::Tasks => self.task_summary(),
            DialogKind::Task => {
                let Some(summary) = dialog.ticket.and_then(|id| self.detail_summary(id)) else {
                    return;
                };
                summary
            }
            _ => return,
        };
        if let Some(dialog) = self.dialog.as_mut() {
            dialog.body = body
        }
    }
    pub(super) fn open_task(&mut self, ticket: Ticket, from_tasks: bool) -> Result<(), Reject> {
        let body = self.detail_summary(ticket).ok_or(Reject::Stale)?;
        let label = if self.progress().is_some_and(|p| p.ticket == ticket) {
            "取消运行"
        } else {
            "取消排队"
        };
        let mut panel = Dialog::new(
            DialogKind::Task,
            "任务详情",
            body,
            vec![
                Entry::new("保留任务", "Esc", Intent::Back),
                Entry::new(label, format!("#{ticket}"), Intent::Cancel { ticket }),
            ],
        );
        panel.ticket = Some(ticket);
        panel.from_tasks = from_tasks;
        self.dialog = Some(panel);
        Ok(())
    }
    pub(super) fn refresh_task_detail(&mut self) {
        let Some(old) = self.dialog.as_ref() else {
            return;
        };
        let from_tasks = old.from_tasks;
        let ticket = old.ticket;
        if let Some(ticket) = ticket
            && self.open_task(ticket, from_tasks).is_ok()
        {
            return;
        }
        // The inspected job completed or was removed. Never transfer its
        // cancellation button to a different job that inherited the row.
        if from_tasks {
            self.open_tasks()
        } else {
            self.open_records()
        }
    }
    pub(super) fn open_tasks(&mut self) {
        if self.job.is_none() {
            self.open_records();
            return;
        }
        let mut entries = Vec::new();
        for (index, task) in self.tasks().enumerate() {
            let state = if index == 0 { "运行" } else { "等待" };
            entries.push(Entry::new(
                format!("{state} · {}", task.name),
                format!("#{}", task.ticket),
                Intent::InspectTask {
                    ticket: task.ticket,
                },
            ));
        }
        if !self.records.is_empty() {
            entries.push(Entry::new(
                format!("最近记录 · {}", self.records.len()),
                "history",
                Intent::TaskHistory,
            ));
        }
        let mut dialog = Dialog::new(DialogKind::Tasks, "任务管理", self.task_summary(), entries);
        if !self.records.is_empty()
            && self.dialog.as_ref().is_some_and(|old| {
                old.kind == DialogKind::Records
                    || old.items.get(old.index).is_some_and(|item| {
                        matches!(item.decision, Decision::Send(Intent::TaskHistory))
                    })
            })
        {
            dialog.index = dialog.items.len() - 1;
        }
        let current = self
            .dialog
            .as_ref()
            .and_then(|previous| match previous.kind {
                DialogKind::Task => previous.ticket,
                DialogKind::Tasks => {
                    previous
                        .items
                        .get(previous.index)
                        .and_then(|old| match old.decision {
                            Decision::Send(Intent::InspectTask { ticket }) => Some(ticket),
                            _ => None,
                        })
                }
                _ => None,
            });
        if let Some(ticket) = current
            && let Some(index) = self.tasks().position(|p| p.ticket == ticket)
        {
            dialog.index = index
        }
        self.dialog = Some(dialog)
    }
    pub(super) fn open_records(&mut self) {
        let mut lines = vec![];
        for record in &self.records {
            let label = match record.outcome {
                Outcome::Completed => "已完成",
                Outcome::Cancelled => "已取消",
                Outcome::Failed => "失败",
            };
            lines.push(format!("{label} · {}", record.task.name));
            if !record.message.is_empty()
                && (record.outcome == Outcome::Failed
                    || !record.message.contains(&record.task.name))
                && record.outcome != Outcome::Cancelled
            {
                lines.push(format!("  {}", record.message));
            }
        }
        if lines.is_empty() {
            lines.push("暂无任务记录".into())
        }
        let mut panel = Dialog::new(
            DialogKind::Records,
            "最近任务记录",
            lines.join("\n"),
            vec![Entry::new("返回", "Esc", Intent::Back)],
        );
        panel.from_tasks = self.job.is_some() && self.dialog.as_ref().is_some_and(|d| d.from_tasks);
        self.dialog = Some(panel);
    }
}
