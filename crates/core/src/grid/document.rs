use super::{Cells, FrameTime, Metrics, Region, Scene};
use crate::{Control, DialogKind, Intent, Session};
use unicode_width::UnicodeWidthStr;

impl Scene {
    /// Paint the same content as the windowed hosts, reserving terminal-only
    /// commands for the real TTY. The adapter owns the last line of key hints.
    pub fn terminal(s: &Session, metrics: Metrics, phase: usize) -> Self {
        let doc = Self::build(
            s,
            metrics,
            FrameTime::snapshot(phase),
            true,
            false,
            None,
            None,
        );
        #[cfg(feature = "overlays")]
        let doc = {
            let mut doc = doc;
            super::overlays::FlashClock::default().present(&mut doc, s, 0, None);
            doc
        };
        doc
    }

    pub(super) fn build(
        s: &Session,
        metrics: Metrics,
        clock: FrameTime,
        tty: bool,
        editing: bool,
        previous: Option<&Scene>,
        scroll: Option<usize>,
    ) -> Self {
        let m = metrics.normalized();
        let mut doc = Self::blank(s, m, clock, tty, editing);
        #[cfg(not(feature = "overlays"))]
        let _ = scroll;
        #[cfg(feature = "overlays")]
        if let Some(dialog) = s.dialog()
            && let Some(splash) = &dialog.splash
        {
            doc.opening(s, dialog, splash, previous);
            doc.prepare(previous, s.preferences().motion);
            return doc;
        }
        #[cfg(feature = "overlays")]
        if let Some(style) = doc.panel_style(s, editing) {
            let mut panel = Self::blank(s, m, clock, tty, editing);
            panel.style.vertical_margin = Some(0);
            panel.style.dialog_width = panel.panel_width(
                style,
                s.dialog().is_some_and(|d| d.kind == DialogKind::Choose),
            );
            panel.content(s, clock, tty, editing);
            if panel.float(s, style, previous, scroll) {
                panel.prepare(previous, s.preferences().motion);
                return panel;
            }
        }
        doc.content(s, clock, tty, editing);
        doc.margins(tty);
        doc.prepare(previous, s.preferences().motion);
        doc
    }
    pub(super) fn blank(
        s: &Session,
        m: Metrics,
        clock: FrameTime,
        tty: bool,
        editing: bool,
    ) -> Self {
        let spec = s.resolve(m);
        Self {
            #[cfg(feature = "overlays")]
            overlay: None,
            #[cfg(feature = "motion")]
            transition: None,
            #[cfg(feature = "motion")]
            entrance: None,
            #[cfg(feature = "motion")]
            wordmark: None,
            #[cfg(feature = "motion")]
            transition_origin: None,
            #[cfg(feature = "motion")]
            window_fade: None,
            #[cfg(feature = "motion")]
            transition_group: s.transitions.as_ref().map(|(_, group)| group.clone()),
            #[cfg(feature = "overlays")]
            flash: None,
            version: 0,
            revision: s.revision(),
            cols: m.cols,
            rows: 0,
            footer: 0,
            start: 0,
            end: 0,
            metrics: m,
            feedback_end: None,
            scope: "main",
            page: s.page_id().into(),
            can_back: s.can_go_back(),
            can_forward: s.can_go_forward() && !editing,
            page_depth: s.page_depth(),
            queued: s.queued(),
            can_manage_tasks: s.has_task_center(),
            title: s.title().into(),
            focus: String::new(),
            theme: *s.theme(),
            style: spec.style,
            hierarchy: spec.hierarchy,
            cues: s.resolved_cues(spec.style.symbols),
            feedback: s.feedback_colors(),
            page_layout: spec.layout,
            panes: None,
            status_error: s.status().error,
            #[cfg(feature = "overlays")]
            status_serial: s.status().serial,
            notice: s.status().clone(),
            task: s.progress().cloned(),
            dirty: s.dirty(),
            animated: false,
            next_ms: None,
            identity: s.view_token().clone(),
            terminal_host: tty,
            terminal_entry: None,
            #[cfg(feature = "components")]
            body_bottom: 0,
            clock,
            layers: Vec::new(),
            ink: vec![],
            nodes: vec![],
        }
    }
    fn content(&mut self, s: &Session, clock: FrameTime, tty: bool, editing: bool) {
        let doc = self;
        if let Some(dialog) = s.dialog() {
            if dialog.items.iter().any(|entry| entry.checked.is_some())
                && let Some(id) = s.form().focus_id()
            {
                doc.cues = s.cues_for(id, doc.cues);
            }
            doc.dialog(dialog, tty);
        } else if editing && let Some(field) = s.form().current() {
            // A single-action prompt can keep its position and surrounding
            // title while the host mounts an IME. It still uses the regular
            // edit/commit protocol, so cancellation cannot mutate the form.
            #[cfg(feature = "components")]
            let anchored = if field.presentation == Some(crate::Presentation::Prompt)
                && let Some(button) = s.submit_target(&field.id)
            {
                doc.page(s, clock.phase(), tty);
                doc.anchor_editor(field, &button, !s.task_notice)
            } else {
                false
            };
            #[cfg(not(feature = "components"))]
            let anchored = false;
            if !anchored {
                doc.edit(field, !s.task_notice);
            }
        } else {
            doc.page(s, clock.phase(), tty);
        }
    }
    pub(super) fn margins(&mut self, tty: bool) {
        let doc = self;
        let m = doc.metrics;
        // A trailing page margin is scrollable content when there are no
        // footer controls. Never pin an empty strip over the body.
        let bottom = doc.vertical_margin();
        if doc.end == doc.rows {
            doc.end += bottom;
        }
        doc.rows += bottom;
        // Keep task cancellation and dialog dismissal within thumb reach on
        // overflowing pages. Native terminal clipping reserves its own bars.
        let viewport = usize::from(m.rows);
        let suffix = doc.rows - doc.end;
        if !tty && doc.rows > viewport && viewport >= 9 && suffix * 2 <= viewport {
            doc.footer = suffix;
        }
    }

    fn vertical_margin(&self) -> usize {
        let room = self.metrics.rows.saturating_sub(8) / 2;
        usize::from(
            self.style
                .vertical_margin
                .unwrap_or(0)
                .min(room)
                .min(self.metrics.rows / 4),
        )
    }

    pub(super) fn page(&mut self, s: &Session, phase: usize, tty: bool) {
        let m = self.metrics;
        let t = self.theme;
        let touch = m.touch_mode();
        let area = m.page_area(self.page_layout, self.style);
        let w = area.w;
        let fullscreen = self.page_layout == crate::PageLayout::Fullscreen;
        let chrome = s.current_chrome();
        let tools = chrome.toolbar != crate::Toolbar::Hidden;
        let compact = chrome.toolbar == crate::Toolbar::Compact;
        let has_back = chrome.back && s.page_has_back();
        let progress = s.progress().filter(|_| chrome.task_bar);
        let show_status = chrome.status || progress.is_some() || chrome.errors && s.status().error;
        let roomy = m.rows >= 16 && !fullscreen;
        let height = usize::from(m.min_h);
        // At six rows a touch terminal can fit three two-row bands. Share
        // the top band between the focused name, status and exit/cancel.
        let inline_status = tty && touch && m.rows < 8 && show_status;
        let top = if self.style.vertical_margin.is_some() {
            self.vertical_margin()
        } else if roomy && !tty && touch {
            1
        } else if roomy {
            2
        } else {
            0
        };
        let mut y = self.vertical_margin();
        if chrome.header || has_back || inline_status {
            let mut header = area.line(top);
            let mut header_end = header.end();
            if tty && touch && (tools || inline_status && progress.is_some()) {
                let width = m.min_w.max(6);
                let key = header.tail(width);
                let hit = Cells {
                    y: header.end().saturating_sub(height),
                    h: height,
                    ..key
                };
                let (id, label, intent) = if inline_status && let Some(job) = progress {
                    ("stop", "取消", Intent::Cancel { ticket: job.ticket })
                } else {
                    ("quit", "退出", Intent::Quit)
                };
                self.fill(key, t.surface);
                self.framed(key, label, self.cues.button, t.warning, true);
                self.nodes.push(Region::command(id, hit, label, intent));
                // A gap is optional. Two full touch targets and space for
                // one wide glyph take precedence on short terminals.
                let gap = u16::from(!has_back || header.w > 2 * width + 2);
                header.w -= width + gap;
                header_end = hit.end();
            }
            // A common span keeps the title and any short-screen
            // status clear of the complete back target.
            let back_width = m
                .min_w
                .max(6)
                .max(10.min(header.w.saturating_sub(10)))
                .min(header.w);
            let back_gap = self
                .style
                .column_gap
                .clamp(1, 3)
                .min(header.w.saturating_sub(back_width + 4));
            let skip = if has_back { back_width + back_gap } else { 0 };
            if has_back {
                let hit = Cells {
                    h: height,
                    ..header.sub(0, back_width)
                };
                #[cfg(feature = "components")]
                let directional = s.components.directional_buttons;
                #[cfg(not(feature = "components"))]
                let directional = false;
                if directional {
                    let text = if self.style.symbols.ascii_markers() {
                        "< 返回"
                    } else {
                        "← 返回"
                    };
                    self.strong(hit, text, self.cues.action.color(t));
                    self.nodes
                        .push(Region::command("back", hit, "返回", Intent::Back));
                } else {
                    self.button(hit, "back", "返回", "返回", Intent::Back);
                }
                header_end = header_end.max(hit.end());
                header = header.skip(skip);
                if header.w < 2 {
                    // Both keys fill the band. Give the title and status
                    // their own lines instead of emitting empty landmarks.
                    header = area.line(header_end);
                    header_end = header.end();
                } else if !inline_status && !chrome.metadata {
                    header.h = height;
                }
            }
            if inline_status {
                let line = header.line(1);
                header_end = header_end.max(line.end());
                if let Some(job) = progress.filter(|_| !chrome.errors || !s.status().error) {
                    let msg = format!("{}% {}", job.percent, job.name);
                    self.put(line, &msg, t.positive);
                    self.nodes
                        .push(Region::new("progress", line, "status", msg));
                } else {
                    self.notice_line(s, line, true);
                }
            }
            if chrome.header {
                let state = if !chrome.metadata {
                    ""
                } else if self.dirty {
                    "* 未保存"
                } else {
                    "无修改"
                };
                let mark = if chrome.metadata && self.dirty && header.w < 46 {
                    " *"
                } else {
                    ""
                };
                if chrome.metadata && header.w >= 46 {
                    let end = format!("{}  /  {}", t.name, state);
                    let n = end.width().min(usize::from(header.w / 2)) as u16;
                    self.put(
                        header.tail(n),
                        &end,
                        if self.dirty { t.warning } else { t.muted },
                    );
                    header.w -= n + 1;
                }
                let logo = self.style.symbols.brand;
                let wordmark = s.brand_name().to_ascii_uppercase();
                let name = if logo.is_empty() {
                    format!("{wordmark}  /  {}{mark}", s.title())
                } else {
                    format!("{logo}  {wordmark}  /  {}{mark}", s.title())
                };
                let title = if inline_status && let Some(field) = s.form().current() {
                    format!("{}{mark}", field.label)
                } else if name.width() <= usize::from(header.w) {
                    #[cfg(feature = "motion")]
                    if s.entrance_ms > 0 && wordmark.width() > 0 {
                        let inset = if logo.is_empty() { 0 } else { logo.width() + 2 };
                        self.wordmark = Some(Cells::new(
                            header.x + inset as u16,
                            header.y + (header.h - 1) / 2,
                            wordmark.width() as u16,
                            1,
                        ));
                    }
                    name
                } else {
                    format!("{}{mark}", s.title())
                };
                let title_color = self.hierarchy.title.color(t);
                // A scrollable window can wrap a long title. A TTY needs a fixed
                // header so the current control remains reachable at six rows.
                if !tty && title.width() > usize::from(header.w) {
                    let wrapped = super::wrap(&title, header.w.into());
                    header.h = wrapped.len();
                    for (row, line) in wrapped.iter().enumerate() {
                        self.strong(header.line(row), line, title_color);
                    }
                    header_end = header_end.max(header.end());
                } else {
                    self.strong(header, &title, title_color);
                }
                let mut head = Region::heading("title", header, s.title(), 1);
                head.value = state.into();
                head.help = s.subtitle_text().into();
                self.nodes.push(head);
            }
            y = header_end;
            if chrome.header && roomy {
                if !tty && touch && !s.subtitle_text().is_empty() {
                    y += self.paragraph(area.x, y, area.w, s.subtitle_text(), t.muted);
                } else if tools && !compact || !s.subtitle_text().is_empty() {
                    self.put(area.line(y), s.subtitle_text(), t.muted);
                    y += 1;
                }
                y += 1;
            }
        }
        let pad_height = if tty && touch {
            2
        } else {
            usize::from(chrome.hints)
        };
        // Keep both task actions reachable with large type on a narrow
        // screen. Reserve the widest percent to avoid reflow during a tap.
        let key_width = m.min_w.max(6);
        let stack_tasks = !tty
            && s.background_running()
            && progress.is_some_and(|p| {
                usize::from(w) < usize::from(key_width * 2) + 8 + p.name.width().min(32)
            });
        let status_height = if inline_status || !show_status {
            0
        } else if progress.is_some() {
            height + usize::from(stack_tasks)
        } else {
            1
        };
        let footer = pad_height + status_height + usize::from(show_status && m.rows >= 10);
        // Keep a full control and its label visible before adding the
        // toolbar. The command palette remains available on the soft keys.
        if tools && (!tty || m.rows >= 9 && area.h > y + footer + height * 2) {
            let h = height;
            let mut bar = Cells { y, h, ..area };
            let mut count = 0;
            let actions = [
                if compact {
                    ("find", "命令", "/ 命令", Intent::Palette)
                } else {
                    ("find", "查找", "/ 查找", Intent::Palette)
                },
                ("save", "保存", "^S 保存", Intent::Save),
                ("preview", "预览", "v 预览", Intent::Panel),
                ("theme", "主题", "F2 主题", Intent::CycleTheme),
                ("discard", "放弃", "^R 放弃", Intent::Discard),
                ("undo", "撤销", "撤销", Intent::Undo),
                ("redo", "重做", "重做", Intent::Redo),
                ("help", "帮助", "? 帮助", Intent::Help),
                ("quit", "退出", "q 退出", Intent::Quit),
            ];
            for (id, label, key, intent) in actions {
                if compact && !matches!(id, "find" | "save" | "preview" | "quit") {
                    continue;
                }
                if id == "preview" && s.panel_title().is_none() || id == "quit" && (!tty || touch) {
                    continue;
                }
                let glyph = if touch || w < 60 { label } else { key };
                let width = (glyph.width() as u16 + 2).max(m.min_w);
                if bar.w < width {
                    if !tty && (count < 2 || id == "preview") {
                        bar = Cells {
                            y: bar.end(),
                            h,
                            ..area
                        };
                    } else {
                        break;
                    }
                }
                let rect = bar.sub(0, width);
                let disabled = id == "undo" && !s.can_undo() || id == "redo" && !s.can_redo();
                let command_tone = self.hierarchy.commands.unwrap_or(self.cues.action);
                self.keycap(rect, glyph, self.cues, disabled, command_tone.color(t));
                let mut command = Region::command(id, rect, label, intent);
                command.disabled = disabled;
                self.nodes.push(command);
                bar = bar.skip(width + 1);
                count += 1;
            }
            y = bar.end() + usize::from(roomy && !touch);
        }
        self.start = y;
        self.focus = s
            .form()
            .focus_id()
            .map(|v| format!("field:{v}"))
            .unwrap_or_default();
        let available = area
            .h
            .saturating_sub(y + footer + self.vertical_margin())
            .max(1);
        let body = Cells {
            y,
            h: available,
            ..area
        };
        #[cfg(feature = "components")]
        {
            self.body_bottom = body.end();
        }
        self.end = self.compose(s, body, phase);
        y = self.end;
        if inline_status {
            self.rows = y + pad_height;
            return;
        }
        let placed = !chrome.status && s.status().error && self.region("status").is_some();
        let show_status = show_status && (!placed || progress.is_some());
        if show_status && m.rows >= 10 {
            self.rule(area.line(y));
            y += 1;
        }
        let status = Cells {
            y,
            h: status_height,
            ..area
        };
        if let Some(job) = progress {
            let controls = if stack_tasks {
                Cells {
                    y: y + 1,
                    h: height,
                    ..status
                }
            } else {
                status
            };
            let cancel = controls.tail(if stack_tasks { w / 2 } else { key_width });
            let mut track = controls.sub(0, w - cancel.w);
            if s.background_running() && (stack_tasks || track.w >= key_width + 6) {
                let room = if stack_tasks { track.w } else { track.w - 4 };
                let count = format!("队列 {}", s.queued() + 1);
                let text = if s.queued() != 0 && count.width() + 2 <= usize::from(room) {
                    count.as_str()
                } else {
                    "任务"
                };
                let size = if stack_tasks {
                    room
                } else {
                    key_width.max(text.width() as u16 + 2).min(room)
                };
                self.button(track.tail(size), "tasks", text, "任务管理", Intent::Tasks);
                track = if stack_tasks {
                    status.line(0)
                } else {
                    track.sub(0, track.w - size)
                };
            }
            let msg = format!("{}  {}%", job.name, job.percent);
            if tty && chrome.errors && s.status().error {
                self.notice_line(s, track.line(0), true);
            } else {
                if msg.width() > usize::from(track.w) {
                    self.put(track, &format!("{}% {}", job.percent, job.name), t.positive);
                } else {
                    self.put(track, &msg, t.positive);
                }
                self.nodes
                    .push(Region::new("progress", track, "status", msg));
            }
            self.button(
                cancel,
                "stop",
                "取消",
                "取消任务",
                Intent::Cancel { ticket: job.ticket },
            );
            y += status_height;
            if chrome.errors && s.status().error && !tty && !placed {
                y += self.notice_line(s, Cells { y, h: 1, ..area }, false);
            }
        } else if show_status {
            y += self.notice_line(s, status, tty);
        }
        self.rows = y;
        if tty {
            self.rows += pad_height;
        } else if chrome.hints {
            let hint = if compact && touch {
                "点按调整   命令中可撤销"
            } else if !touch && s.uses_spatial_navigation() {
                if w >= 46 {
                    "方向键 移动或调值   Tab 切换   Enter 操作"
                } else {
                    "方向键 移动或调值"
                }
            } else if compact {
                "↑↓ 选择  ←→ 调整  / 命令  ^Z 撤销"
            } else if touch {
                "点按调整   / 查找更多命令"
            } else if w >= 64 {
                "↑↓ 选择   ←→ 调整   Enter 编辑   / 查找   ^S 保存   ^Z 撤销"
            } else {
                "↑↓ 选择  ←→ 调整  / 查找"
            };
            if w >= hint.width() as u16 && y < usize::from(m.rows) {
                self.put(area.line(y), hint, t.muted);
                self.rows += 1;
            }
        }
    }

    fn notice_line(&mut self, s: &Session, mut status: Cells, tty: bool) -> usize {
        let t = self.theme;
        let n = s.status();
        let (at, total) = s.form().position();
        let msg = if n.error {
            format!("{} {}", self.style.symbols.invalid, n.text)
        } else {
            n.text.clone()
        };
        // A bare fraction next to a table or pager looks like another
        // page count. Give the status message priority when space is tight.
        let count = format!("控件 {at}/{total}");
        let tail = if s.current_chrome().metadata
            && total > 0
            && count.width() + msg.width() < usize::from(status.w)
        {
            count.width() as u16
        } else {
            0
        };
        let room = status.w - tail - u16::from(tail > 0);
        let lines = super::wrap(&msg, room.into());
        let limit = if tty {
            1
        } else {
            usize::from(self.metrics.rows / 5).clamp(1, 3)
        };
        status.h = lines.len().min(limit);
        for (i, line) in lines.iter().take(limit).enumerate() {
            let rect = status.line(i).sub(0, room);
            let color = if n.error { t.error } else { t.positive };
            if i + 1 == limit && lines.len() > limit {
                self.put(rect, &format!("{}…", line), color);
            } else {
                self.put(rect, line, color);
            }
        }
        self.put(status.line(0).tail(tail), &count, t.muted);
        self.nodes
            .push(Region::new("status", status, "status", &n.text));
        status.h
    }

    pub(super) fn button(
        &mut self,
        rect: Cells,
        id: &str,
        text: &str,
        label: &str,
        intent: Intent,
    ) {
        self.keycap(
            rect,
            text,
            self.cues,
            false,
            self.cues.action.color(self.theme),
        );
        self.nodes.push(Region::command(id, rect, label, intent));
    }

    fn panel_header(&mut self, title: &str) -> (Cells, usize) {
        self.title = title.into();
        let room = self.metrics.page_area(self.page_layout, self.style).w;
        let width = self
            .style
            .dialog_width
            .clamp((self.metrics.min_w * 2).max(12), room);
        let area = Cells::new((self.cols - width) / 2, 0, width, 1);
        let heading = crate::layout::paragraph(title).style(crate::TextStyle {
            tone: self.hierarchy.title,
            ..crate::TextStyle::heading(&self.style, 2)
        });
        let top = self.vertical_margin();
        let height = self.heading("title", area.line(top), &heading, 1);
        (area, top + height)
    }

    fn dialog(&mut self, d: &crate::Dialog, tty: bool) {
        let t = self.theme;
        self.scope = match d.kind {
            #[cfg(feature = "overlays")]
            DialogKind::Popup => "popup",
            #[cfg(feature = "overlays")]
            DialogKind::Splash => unreachable!("dedicated startup scene"),
            DialogKind::Tasks => "tasks",
            DialogKind::Task => "task",
            DialogKind::Records => "panel",
            DialogKind::Palette => "palette",
            DialogKind::Help => "help",
            DialogKind::Panel => "panel",
            DialogKind::Choose => "choose",
            DialogKind::Quit => "quit",
            DialogKind::Discard => "discard",
        };
        let reading = matches!(
            d.kind,
            DialogKind::Help | DialogKind::Panel | DialogKind::Records
        );
        let height = self.metrics.min_h as usize;
        let (area, mut y) = self.panel_header(&d.title);
        let gap = if self.metrics.rows >= 12 && !tty {
            usize::from(self.style.row_gap.min(1))
        } else {
            0
        };
        y += gap;
        // On very short touch viewports (typically above a soft keyboard)
        // a second fixed row would leave no room for search results.
        let close_width = self.metrics.min_w.max(6);
        let inline_back = d.kind == DialogKind::Palette
            && self.metrics.touch_mode()
            && self.metrics.rows < 9
            && area.w >= close_width + self.metrics.min_w;
        if d.kind == DialogKind::Palette {
            let rect = Cells {
                y,
                h: height,
                ..area
            };
            self.fill_control(rect, 1, t.surface);
            let prefix = if inline_back && area.w < 2 + close_width + self.metrics.min_w {
                0
            } else {
                2
            };
            if prefix != 0 {
                self.put(rect, "/ ", t.accent);
            }
            let input = if inline_back {
                rect.sub(prefix, rect.w - prefix - close_width)
            } else {
                rect.skip(2)
            };
            // Other hosts mount a real input here. Painting the query again
            // would expose old text through a selection or an IME overlay.
            if tty {
                self.put(input, &d.query, t.foreground);
            }
            let mut search = Region::new("search", input, "input", "查找设置与命令");
            search.value = d.query.clone();
            self.nodes.push(search);
            if inline_back {
                self.button(rect.tail(close_width), "back", "返回", "返回", Intent::Back);
            }
            y += height;
        }
        self.start = y;
        if !d.paragraphs.is_empty() {
            let lines = super::prose::Lines::new(&d.paragraphs, area.w, usize::MAX);
            y = self.prose("description", Cells { y, ..area }, &lines);
        } else if !d.body.is_empty() {
            let mut text = d.body.clone();
            if d.kind == DialogKind::Help && tty {
                text.push_str("\nF6 切到线性模式，q 请求退出。按 ↑↓ 滚动本页。");
            }
            let limit = tty && !reading;
            #[cfg(feature = "overlays")]
            let limit = limit && d.kind != DialogKind::Popup;
            let max = if limit {
                usize::from(self.metrics.rows)
                    .saturating_sub(y + height * 3)
                    .clamp(1, 3)
            } else {
                usize::MAX
            };
            let n = super::wrap(&text, area.w.into());
            let lines = n.len().min(max);
            for (i, line) in n.into_iter().take(max).enumerate() {
                self.put(
                    area.line(y + i),
                    line,
                    if reading { t.foreground } else { t.muted },
                );
            }
            self.nodes.push(Region::new(
                "description",
                Cells {
                    y,
                    h: lines,
                    ..area
                },
                "read",
                text,
            ));
            y += lines;
        }
        if y > self.start && !reading {
            y += gap;
        }
        if !reading {
            if d.items.is_empty() {
                self.put(area.line(y), "无匹配项", t.muted);
                self.nodes
                    .push(Region::new("empty", area.line(y), "status", "无匹配项"));
                y += 1;
            }
            let has_hints = area.w >= 42 && d.items.iter().any(|item| !item.hint.is_empty());
            for (index, item) in d.items.iter().enumerate() {
                let selected = index == d.index;
                let hint = if has_hints { 16 } else { 0 };
                let inset = self.control_inset(area.w - hint);
                let width = area.w - hint - inset * 2 - 4;
                let labels = super::wrap(&item.label, width.into());
                let rect = Cells {
                    y,
                    h: height.max(labels.len()),
                    ..area
                };
                let focus = self.style.focus.color(t);
                let filled = selected && self.style.highlight == crate::Highlight::Fill;
                let fg = if filled {
                    t.background
                } else if selected {
                    focus
                } else if item.checked == Some(true) {
                    self.cues.selected.color(t)
                } else {
                    t.foreground
                };
                if selected {
                    self.fill_control(rect, labels.len(), if filled { focus } else { t.surface });
                }
                let first = if labels.len() == 1 {
                    rect
                } else {
                    rect.line(0)
                };
                if selected {
                    self.strong(first, &self.style.symbols.focus.to_string(), fg);
                }
                if let Some(checked) = item.checked {
                    self.strong(
                        first.sub(inset, 1),
                        &self.cues.mark(checked).to_string(),
                        fg,
                    );
                } else {
                    let color = if selected {
                        fg
                    } else {
                        self.cues.action.color(t)
                    };
                    self.strong(first.sub(inset, 1), &self.cues.button[0].to_string(), color);
                    self.strong(
                        first.sub(inset + 3 + width, 1),
                        &self.cues.button[1].to_string(),
                        color,
                    );
                }
                let align = crate::Align::Start;
                #[cfg(feature = "overlays")]
                let align = if d.kind == DialogKind::Popup && !has_hints {
                    self.style.button_align
                } else {
                    align
                };
                for (n, l) in labels.iter().enumerate() {
                    self.write(
                        if n == 0 { first } else { rect.line(n) }.sub(inset + 2, width),
                        l,
                        fg,
                        false,
                        align,
                    );
                }
                if hint > 0 {
                    self.put(
                        rect.tail(hint).sub(0, hint - inset.min(hint / 2)),
                        &item.hint,
                        if selected { fg } else { t.muted },
                    );
                }
                let id = format!("pick:{index}");
                if selected {
                    self.focus = id.clone();
                }
                let mut node = Region::command(id, rect, &item.label, Intent::Pick { index });
                node.help = item.hint.clone();
                if item.checked.is_some() {
                    node.role = "option";
                    node.checked = item.checked;
                }
                self.nodes.push(node);
                y += rect.h;
            }
        }
        self.end = y;
        // A popup can provide its own explicit, safely selected dismissal
        // (e.g. "Keep file"). Avoid a second return button when it fits.
        #[cfg(feature = "overlays")]
        let inline_back = inline_back
            || d.kind == DialogKind::Popup
                && y <= usize::from(self.metrics.rows)
                && d.items.iter().any(|item| {
                    matches!(item.decision, crate::dialog::Decision::Send(Intent::Back))
                });
        if inline_back {
            self.rows = y;
            if self.focus.is_empty() {
                self.focus = "search".into();
            }
            return;
        }
        let h = height;
        y += gap;
        let close = Cells { y, h, ..area };
        self.button(
            close,
            "back",
            if tty { "Esc 返回" } else { "返回" },
            "返回",
            Intent::Back,
        );
        self.rows = y + h;
        if self.focus.is_empty() {
            self.focus = "back".into();
        }
    }

    #[cfg(feature = "components")]
    fn anchor_editor(&mut self, field: &crate::Field, button: &str, field_notice: bool) -> bool {
        let input_id = format!("field:{}", field.id);
        let action_id = format!("field:{button}");
        let pair = self
            .region(&input_id)
            .zip(self.region(&action_id))
            .and_then(|(input, action)| {
                let r = input.rect;
                let a = action.rect;
                let fits = a.y == r.y && a.x >= r.right() || a.y >= r.end();
                let active_before = self
                    .nodes
                    .iter()
                    .any(|n| n.intent.is_some() && n.rect.y < r.y);
                (fits
                    && !active_before
                    && self.layers.is_empty()
                    && self.panes.as_ref().is_none_or(|p| {
                        p.navigation.is_none() && p.preview.is_none() && p.inspector.is_none()
                    })
                    && !input.disabled
                    && !action.disabled
                    && action.role == "button"
                    && a.end() <= usize::from(self.metrics.rows).max(6))
                .then(|| (r, a, action.label.clone()))
            });
        let Some((rect, submit, label)) = pair else {
            self.nodes.clear();
            self.ink.clear();
            self.layers.clear();
            self.panes = None;
            self.animated = false;
            self.start = 0;
            return false;
        };
        self.panes = None;
        self.nodes.retain(|n| n.rect.end() <= rect.y);
        self.ink.retain(|n| n.rect.end() <= rect.y);
        self.scope = "edit";
        self.focus = "edit".into();
        self.title = field.label.clone();
        let t = self.theme;
        self.fill(rect, t.surface);
        let mut input = Region::new("edit", rect, "input", &field.label);
        input.value = field.control.formatted();
        input.help = field.help.clone();
        input.invalid = field_notice && self.notice.error;
        self.nodes.push(input);
        self.fill(submit, t.accent);
        self.framed(submit, &label, self.cues.button, t.background, true);
        self.nodes
            .push(Region::new("commit", submit, "button", label));
        let x = rect.x.min(submit.x);
        let w = rect.right().max(submit.right()) - x;
        let mut y = submit.end().max(rect.end());
        if self.notice.error {
            let msg = self.notice.text.clone();
            let h = self.paragraph(x, y, w, &msg, t.error);
            self.nodes
                .push(Region::new("error", Cells::new(x, y, w, h), "status", msg));
            y += h;
        }
        let cancel = Cells::new(x, y + usize::from(self.metrics.rows >= 12), w, rect.h);
        self.keycap(cancel, "取消", self.cues, false, t.foreground);
        self.nodes
            .push(Region::new("cancel", cancel, "button", "取消"));
        self.end = cancel.end();
        self.rows = self.end;
        true
    }

    fn edit(&mut self, field: &crate::Field, field_notice: bool) {
        let t = self.theme;
        let (initial, hint, role) = match &field.control {
            Control::Text {
                value,
                limit,
                multiline,
            } => (
                value.clone(),
                format!("最多 {limit} 个字符"),
                if *multiline { "textarea" } else { "input" },
            ),
            Control::Stepper {
                value,
                min,
                max,
                unit,
            } => (
                value.to_string(),
                format!("范围 {min} – {max} {unit}"),
                "number",
            ),
            _ => unreachable!("only text and stepper open the editor"),
        };
        self.scope = "edit";
        self.focus = "edit".into();
        let (area, mut y) = self.panel_header(&format!("编辑{}", field.label));
        let h = usize::from(self.metrics.min_h);
        y += self.paragraph(area.x, y, area.w, &hint, t.muted);
        let lines = if role == "textarea" {
            usize::from(self.metrics.rows)
                .saturating_sub(y + h + 2)
                .clamp(3, 10)
                .max(h)
        } else {
            h
        };
        let rect = Cells {
            y,
            h: lines,
            ..area
        };
        self.fill(rect, t.surface);
        let mut input = Region::new("edit", rect, role, &field.label);
        input.value = initial;
        input.help = hint;
        input.invalid = field_notice && self.notice.error;
        self.nodes.push(input);
        y += lines;
        let row = Cells { y, h, ..area };
        let first = row.sub(0, area.w / 2);
        let second = row.skip(first.w);
        self.keycap(first, "取消", self.cues, false, t.foreground);
        self.fill(second, self.cues.action.color(t));
        self.framed(second, "确认", self.cues.button, t.background, true);
        self.nodes
            .push(Region::new("cancel", first, "button", "取消"));
        self.nodes
            .push(Region::new("commit", second, "button", "确认"));
        y += h;
        if self.notice.error {
            let msg = self.notice.text.clone();
            let n = self.paragraph(area.x, y, area.w, &msg, t.error);
            self.nodes.push(Region::new(
                "error",
                Cells { y, h: n, ..area },
                "status",
                msg,
            ));
            y += n;
        }
        if !field.help.is_empty() {
            y += self.paragraph(area.x, y, area.w, &field.help, t.muted);
        }
        self.end = y;
        self.rows = y;
    }
}
