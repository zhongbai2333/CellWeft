//! Line-oriented host. The terminal stays in cooked mode and output only
//! appends. No status animation, cursor motion or terminal escape sequences.
use crate::{Action, Control, DialogKind, Intent, Layout, Session, Signal, Value, storage::Store};
use std::io::{self, BufRead, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const HELP: &str = "n 下一项，p 上一项，list 列表，go 标识 跳转，/关键词 查找，+ 增加或开启，- 减少或关闭，t 切换，set 内容 填写，run 执行，空行重读。对话框内输入序号或 run 确认，back 收起选项或返回上一页，forward 前进，tasks 任务管理，history 任务记录。save 保存，discard 放弃，undo 撤销，redo 重做，status 进度，cancel 取消当前任务，cancel 加编号取消指定任务，retry 重试，theme 切换主题，art 字符画，motion 动态效果，q 退出，? 帮助。";

fn hint(text: &str) -> &str {
    if text == "Esc" { "back" } else { text }
}

pub fn describe(s: &Session) -> String {
    if let Some(d) = s.dialog() {
        let mut result = format!("{}。", d.title);
        if !d.body.is_empty() {
            result.push_str(&format!("\n{}\n", d.body));
        }
        if let Some(item) = d.items.get(d.index) {
            result.push_str(&format!(
                "第 {} 项，共 {} 项。{}。",
                d.index + 1,
                d.items.len(),
                item.label
            ));
            if !item.hint.is_empty() {
                result.push_str(&format!("{}。", hint(&item.hint)));
            }
        } else {
            result.push_str("无匹配项。")
        }
        result.push_str(" n 下一项，p 上一项，list 列表，输入序号确认，back 返回。");
        return result;
    }
    let Some(field) = s.form().current() else {
        if s.layout().is_some() {
            let mut lines = Vec::new();
            if list(s, &mut lines).is_ok() && !lines.is_empty() {
                return String::from_utf8_lossy(&lines).trim_end().to_string();
            }
        }
        return "没有可操作项。".into();
    };
    let value = match &field.control {
        Control::Switch { .. } => format!("开关，{}", field.control.formatted()),
        Control::Stepper { min, max, .. } => {
            format!("{}，范围 {min} 到 {max}", field.control.formatted())
        }
        Control::Text {
            value,
            limit,
            multiline: true,
        } => format!("多行文本，最多 {limit} 个字符，使用 lines 加 JSON 字符串填写。{value}"),
        Control::Text { value, limit, .. } => format!(
            "文本，{}，最多 {limit} 个字符",
            if value.is_empty() { "空" } else { value }
        ),
        Control::Choice { .. } => format!("单选，{}，输入 run 展开选项", field.control.formatted()),
        Control::Button => "按钮，输入 run 执行".into(),
    };
    let value = if let Some(open) = field.expanded() {
        format!(
            "按钮，{}，输入 run 切换",
            if open { "已展开" } else { "已收起" }
        )
    } else {
        value
    };
    let value = s
        .description_of(&field.id)
        .filter(|s| !s.is_empty())
        .unwrap_or(value);
    let (at, total) = s.form().position();
    let mut msg = format!(
        "第 {} 项，共 {} 项。{}，{}。",
        at, total, field.label, value
    );
    if s.layout().is_some() && !field.group.is_empty() {
        msg.insert_str(0, &format!("{}。", field.group));
    }
    if field.read_only {
        msg.push_str("只读。")
    }
    if let Some(error) = s.errors().get(&field.id) {
        msg.push_str(error);
        msg.push('。');
    }
    if !field.help.is_empty() {
        msg.push_str(&field.help);
    }
    msg
}

fn list(s: &Session, out: &mut impl Write) -> io::Result<()> {
    if let Some(d) = s.dialog() {
        for (i, e) in d.items.iter().enumerate() {
            writeln!(out, "{}，{}，{}", i + 1, e.label, hint(&e.hint))?;
        }
    } else {
        let mut number = 0;
        let mut field_line = |i: usize, description: Option<String>| {
            number += 1;
            let f = &s.form().fields()[i];
            let mode = if f.disabled {
                "，禁用"
            } else if f.read_only {
                "，只读"
            } else {
                ""
            };
            format!(
                "{}，{}，{}，{}{}",
                number,
                f.id,
                f.label,
                description
                    .filter(|text| !text.is_empty())
                    .unwrap_or_else(|| match f.expanded() {
                        Some(true) => "已展开".into(),
                        Some(false) => "已收起".into(),
                        None => f.control.formatted(),
                    }),
                mode
            )
        };
        if let Some(layout) = s.layout() {
            let mut result = Ok(());
            layout.visit_visible(s.form(), &mut |node| {
                if result.is_err() {
                    return;
                }
                result = match node {
                    Layout::Field { index } => writeln!(out, "{}", field_line(*index, None)),
                    Layout::Section { title, level, .. } => {
                        writeln!(out, "{level} 级标题，{title}。")
                    }
                    Layout::Paragraph { paragraph, .. } => writeln!(out, "{}", paragraph.text()),
                    _ => match s.description(node) {
                        Some((Some(i), text)) => writeln!(out, "{}", field_line(i, Some(text))),
                        Some((None, text)) if !text.is_empty() => writeln!(out, "{text}"),
                        _ => Ok(()),
                    },
                };
            });
            result?;
        } else {
            for index in 0..s.form().fields().len() {
                writeln!(out, "{}", field_line(index, None))?;
            }
        }
    }
    Ok(())
}

fn set(s: &Session, text: &str) -> Result<Intent, &'static str> {
    let val = match &s.form().current().ok_or("没有可操作项")?.control {
        Control::Text { .. } => Value::Text(text.into()),
        Control::Choice { options, .. } => {
            let o = options
                .iter()
                .find(|o| o.key == text)
                .or_else(|| options.iter().find(|o| o.label == text))
                .ok_or("没有此选项")?;
            Value::Text(o.key.clone())
        }
        Control::Stepper { .. } => Value::Number(text.trim().parse().map_err(|_| "请输入整数")?),
        Control::Switch { .. } => Value::Flag(match text.trim() {
            "1" | "true" | "开" => true,
            "0" | "false" | "关" => false,
            _ => return Err("请输入开或关"),
        }),
        Control::Button => return Err("请用 run 执行按钮"),
    };
    Ok(Action::Set(val).into())
}

fn command(s: &Session, line: &str) -> Result<Intent, &'static str> {
    let cmd = line.trim();
    if let Some(d) = s.dialog() {
        return match cmd {
            "back" | "q" => Ok(Intent::Back),
            "n" => Ok(Action::Next.into()),
            "p" => Ok(Action::Previous.into()),
            "run" => Ok(Action::Activate.into()),
            _ if d.kind == DialogKind::Palette && cmd.starts_with('/') => Ok(Intent::Filter {
                query: cmd[1..].into(),
            }),
            _ => Ok(Intent::Pick {
                index: cmd
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .ok_or("请输入序号或 back")?,
            }),
        };
    }
    Ok(match cmd {
        "n" => Action::Next.into(),
        "p" => Action::Previous.into(),
        "+" => Action::Increase.into(),
        "-" => Action::Decrease.into(),
        "t" => Action::Toggle.into(),
        "undo" => Intent::Undo,
        "redo" => Intent::Redo,
        "run" => Action::Activate.into(),
        "save" => Intent::Save,
        "discard" => Intent::Discard,
        "q" => Intent::Quit,
        "theme" => Intent::CycleTheme,
        "view" => Intent::Panel,
        "art" => Intent::Art,
        "motion" => Intent::Motion,
        "retry" => Intent::Retry,
        "cancel" => Intent::CancelTask,
        "tasks" => Intent::Tasks,
        "history" => Intent::TaskHistory,
        "back" => Intent::Back,
        "forward" => Intent::Forward,
        _ if cmd.starts_with("cancel ") => Intent::Cancel {
            ticket: cmd[7..].trim().parse().map_err(|_| "请输入任务编号")?,
        },
        _ if cmd.starts_with("go ") => Intent::on(cmd[3..].trim(), Action::Focus),
        _ if cmd.starts_with("lines ") => {
            let value: String =
                serde_json::from_str(cmd[6..].trim()).map_err(|_| "请输入带引号的 JSON 字符串")?;
            return set(s, &value);
        }
        _ if cmd == "set" || cmd.starts_with("set ") => {
            return set(s, line.trim_start().strip_prefix("set ").unwrap_or(""));
        }
        _ => return Err("未知操作。输入 ? 查看帮助。"),
    })
}

fn dispatch_line(s: &mut Session, intent: Intent) -> Result<Signal, cellweft_core::Reject> {
    if let Intent::Field {
        id: None,
        action: Action::Set(value),
    } = intent
    {
        let id = s
            .form()
            .focus_id()
            .ok_or(cellweft_core::Reject::NoFocus)?
            .to_owned();
        return s.submit(&id, value);
    }
    s.send(intent)
}

// A validation failure can open a group and move focus on the same page.
// Keep the field name, value and reason together when describe() already
// includes the notice. Unrelated notices must still be announced.
fn field_reads_notice(s: &Session) -> bool {
    s.notice().error
        && s.dialog().is_none()
        && s.form()
            .focus_id()
            .and_then(|id| s.errors().get(id))
            .is_some_and(|error| error == &s.notice().text)
}

fn reading_position(s: &Session) -> (Option<DialogKind>, Option<usize>) {
    match s.dialog() {
        Some(d) => (Some(d.kind), Some(d.index)),
        None => (None, s.form().focus_index()),
    }
}

/// Process a complete line. Returns true for a confirmed exit only.
pub fn handle(
    s: &mut Session,
    store: &mut Store,
    line: &str,
    out: &mut impl Write,
) -> io::Result<bool> {
    let cmd = line.trim();
    let before = s.notice().serial;
    let position = reading_position(s);
    let page = s.view_token().clone();
    match cmd {
        "?" | "help" => writeln!(out, "{HELP}")?,
        "list" => list(s, out)?,
        "status" => {
            if let Some(job) = s.progress() {
                writeln!(out, "{}，进度 {}%。", job.name, job.percent)?;
                for next in s.tasks().skip(1) {
                    writeln!(out, "排队中，编号 {}，{}。", next.ticket, next.name)?;
                }
            } else {
                writeln!(
                    out,
                    "{}。{}",
                    s.notice().text,
                    if s.dirty() {
                        "尚未保存"
                    } else {
                        "暂无修改"
                    }
                )?
            }
        }
        "" => writeln!(out, "{}", describe(s))?,
        _ => {
            let action = if let Some(query) = cmd.strip_prefix('/')
                && s.dialog().is_none()
            {
                let _ = s.send(Intent::Palette);
                Ok(Intent::Filter {
                    query: query.into(),
                })
            } else {
                command(s, line)
            };
            match action {
                Err(msg) => writeln!(out, "{msg}")?,
                Ok(intent) => match dispatch_line(s, intent) {
                    Err(e) => writeln!(out, "{e}")?,
                    Ok(Signal::BeginEdit) => writeln!(out, "使用 set 加空格和内容填写当前项。")?,
                    Ok(sig) => {
                        if store.handle(s, sig) {
                            writeln!(out, "已退出。")?;
                            return Ok(true);
                        }
                        let attached = field_reads_notice(s);
                        if s.notice().serial != before && !attached {
                            writeln!(out, "{}", s.notice().text)?;
                        }
                        if s.view_token() != &page {
                            if let Some(text) = lead(s) {
                                writeln!(out, "{text}")?;
                            }
                            if s.can_go_back() {
                                writeln!(out, "输入 back 返回。")?;
                            }
                        }
                        if s.notice().serial == before
                            || attached
                            || reading_position(s) != position
                            || s.dialog().is_some()
                            || s.view_token() != &page
                        {
                            writeln!(out, "{}", describe(s))?;
                        }
                    }
                },
            }
        }
    }
    out.flush()?;
    Ok(false)
}

// Follow the author's reading order. Speak at most the first meaningful
// display before the first control. Never replay the start of the page
// when returning to a later field or an open dialog with F6.
fn lead(s: &Session) -> Option<String> {
    if s.dialog().is_some() || s.form().position().0 != 1 {
        return None;
    }
    let mut first = None;
    let mut before_control = true;
    s.layout()?.visit_visible(s.form(), &mut |node| {
        if !before_control || first.is_some() {
            return;
        }
        let text = match node {
            Layout::Field { .. } => {
                before_control = false;
                return;
            }
            Layout::Paragraph { paragraph, .. } => paragraph.text().to_owned(),
            _ => match s.description(node) {
                Some((None, text)) => text,
                Some((Some(_), _)) => {
                    before_control = false;
                    return;
                }
                None => return,
            },
        };
        if !text.trim().is_empty() {
            first = Some(text);
        }
    });
    first
}

fn welcome(s: &Session, out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "{}。线性模式。", s.title())?;
    if s.notice().serial > 0 && !field_reads_notice(s) {
        writeln!(out, "{}", s.notice().text)?;
    }
    if let Some(summary) = lead(s) {
        writeln!(out, "{summary}")?;
    }
    writeln!(out, "{}", describe(s))?;
    if let Some(title) = s.panel_title() {
        writeln!(out, "输入 view 打开“{title}”，输入 back 返回。")?;
    }
    writeln!(
        out,
        "n 下一项，p 上一项，run 操作，list 读本页，? 查看全部命令，q 退出。"
    )
}

fn poll_app(
    s: &mut Session,
    out: &mut impl Write,
    update: &mut crate::native::UpdateHook<'_>,
) -> io::Result<Option<Duration>> {
    let page = s.view_token().clone();
    let serial = s.notice().serial;
    let position = reading_position(s);
    let next = crate::native::poll_app(s, update);
    let changed = page != *s.view_token();
    let moved = changed || position != reading_position(s);
    let notice = serial != s.notice().serial;
    if notice && !(moved && field_reads_notice(s)) && !s.notice().text.is_empty() {
        writeln!(out, "{}", s.notice().text)?;
    }
    if changed && let Some(label) = lead(s) {
        writeln!(out, "{label}")?;
    }
    if moved {
        writeln!(out, "{}", describe(s))?;
    }
    if moved || notice {
        out.flush()?;
    }
    Ok(next)
}

pub(crate) fn run(
    s: &mut Session,
    store: &mut Store,
    update: &mut crate::native::UpdateHook<'_>,
) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(8);
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut out = io::stdout().lock();
    welcome(s, &mut out)?;
    out.flush()?;
    let mut tick = Instant::now();
    let interval = Duration::from_millis(90);
    loop {
        let wake = poll_app(s, &mut out, update)?;
        let line = if let Some(job) = s.progress() {
            // Repeated status requests cannot postpone work indefinitely.
            let left = interval.saturating_sub(tick.elapsed());
            if left.is_zero() {
                let serial = s.notice().serial;
                let position = reading_position(s);
                let ticket = job.ticket;
                let _ = s.advance(ticket);
                tick = Instant::now();
                let moved = reading_position(s) != position;
                if s.notice().serial != serial && !(moved && field_reads_notice(s)) {
                    writeln!(out, "{}", s.notice().text)?;
                }
                if moved {
                    writeln!(out, "{}", describe(s))?;
                }
                if moved || s.notice().serial != serial {
                    out.flush()?;
                }
                continue;
            }
            match rx.recv_timeout(wake.map_or(left, |time| time.min(left))) {
                Ok(v) => v,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else if let Some(delay) = wake {
            tick = Instant::now();
            match rx.recv_timeout(delay) {
                Ok(v) => v,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else if let Ok(line) = rx.recv() {
            tick = Instant::now();
            line
        } else {
            break;
        };
        if handle(s, store, &line?, &mut out)? {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Field;

    #[test]
    fn host_updates_announce_once_and_cannot_request_a_busy_loop() {
        let mut s = Session::new("host", "Host", vec![Field::switch("a", "A", false)]).unwrap();
        let mut transcript = Vec::new();
        let wake = poll_app(&mut s, &mut transcript, &mut |s| {
            s.notify("ready", false);
            Some(Duration::ZERO)
        })
        .unwrap();
        assert!(wake.unwrap() >= Duration::from_millis(16));
        assert_eq!(
            poll_app(&mut s, &mut transcript, &mut |_| None).unwrap(),
            None
        );
        assert_eq!(String::from_utf8(transcript).unwrap(), "ready\n");
    }

    #[cfg(feature = "components")]
    #[test]
    fn revealed_input_and_error_are_announced_together_once() {
        use crate::prelude::*;
        let mut s = Session::page(
            "test",
            "范围",
            stack(blocks![
                primary("submit", "确认"),
                disclosure(
                    "more",
                    "选项",
                    Field::stepper("first", "起始章", 7, 1, 64, "")
                )
            ]),
        )
        .unwrap()
        .on_form_button(|_, _| Response::invalid("first", "起始章不能大于结束章"));
        let mut store = Store::default();
        let mut output = Vec::new();
        handle(&mut s, &mut store, "run", &mut output).unwrap();
        assert_eq!(s.form().focus_id(), Some("first"));
        let mut welcome_output = Vec::new();
        welcome(&s, &mut welcome_output).unwrap();
        for transcript in [output, welcome_output] {
            let line = String::from_utf8(transcript).unwrap();
            assert!(
                line.contains("起始章，7，范围 1 到 64。起始章不能大于结束章"),
                "{line}"
            );
            assert_eq!(line.matches("起始章不能大于结束章").count(), 1);
        }
    }

    #[cfg(feature = "components")]
    #[test]
    fn widget_description_replaces_the_underlying_value_in_both_reading_modes() {
        use crate::component::{Context, Painter, State, Widget, control};
        struct Filtered;
        impl Widget for Filtered {
            fn draw(&self, _: &Context<'_>, _: &mut Painter<'_>) {}
            fn describe(&self, _: &Session, _: Option<&Field>, _: &State) -> String {
                "当前结果".into()
            }
        }
        let field = Field::choice("item", "选择", "a", [("a", "上次选择"), ("b", "当前结果")]);
        let s = Session::page("test", "列表", control(field, Filtered)).unwrap();
        let mut output = Vec::new();
        list(&s, &mut output).unwrap();
        for line in [String::from_utf8(output).unwrap(), describe(&s)] {
            assert!(!line.contains("上次选择"), "{line}");
            assert_eq!(line.matches("当前结果").count(), 1);
        }
    }
    #[test]
    fn outline_reads_nested_levels_but_never_the_visual_ornaments() {
        use crate::layout::{lead, note, section};
        let body = section(
            "大类",
            crate::blocks![
                lead("优先").marker(">>>"),
                section(
                    "细节",
                    crate::blocks![note("仅供参考"), Field::button("go", "开始")]
                ),
            ],
        );
        let s = Session::page("outline", "层级", body).unwrap();
        let mut output = Vec::new();
        list(&s, &mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        let order = [
            "2 级标题，大类",
            "优先",
            "3 级标题，细节",
            "仅供参考",
            "开始",
        ]
        .map(|item| text.find(item).unwrap());
        assert!(order.windows(2).all(|p| p[0] < p[1]));
        assert!(!text.contains(">>>") && !text.contains("//"));
    }

    #[test]
    fn opening_uses_reading_order_and_keeps_command_reference_on_demand() {
        use crate::layout::{paragraph, stack};
        let mut s = Session::page(
            "test",
            "测试",
            stack(crate::blocks![
                paragraph("今天有雨"),
                paragraph("全天气温"),
                Field::switch("light", "开灯", true),
                Field::switch("dark", "夜间", false),
            ]),
        )
        .unwrap();
        let mut out = Vec::new();
        welcome(&s, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.find("今天有雨").unwrap() < text.find("开灯").unwrap());
        assert!(text.find("开灯").unwrap() < text.find("? 查看全部命令").unwrap());
        assert!(!text.contains("全天气温") && !text.contains(HELP));
        let mut out = Vec::new();
        let mut store = Store::default();
        handle(&mut s, &mut store, "?", &mut out).unwrap();
        assert!(String::from_utf8(out).unwrap().contains(HELP));
        s.send(Action::Next).unwrap();
        assert!(lead(&s).is_none());
        s.send(Action::Previous).unwrap();
        s.send(Intent::Palette).unwrap();
        assert!(lead(&s).is_none());
    }

    #[test]
    fn panel_separates_user_text_from_linear_instructions() {
        let mut s = Session::new("test", "测试", vec![])
            .unwrap()
            .panel("预览", |_| "每行最多 42 字".into());
        s.send(Intent::Panel).unwrap();
        let text = describe(&s);
        assert!(text.contains("每行最多 42 字\n第 1 项"));
        assert!(text.contains("back 返回"));
        assert!(!text.contains("Esc"));
    }

    #[test]
    fn line_commands_never_leak_control_sequences_and_keep_confirmations() {
        let mut s = Session::new(
            "test",
            "测试",
            vec![
                Field::switch("wrap", "换行", true),
                Field::text("name", "名字", "", 5),
            ],
        )
        .unwrap();
        let mut out = Vec::new();
        let mut store = Store::default();
        for cmd in [
            "list", "t", "n", "set 风", "save", "set 水", "discard", "1", "/名字", "run", "q", "2",
        ] {
            let done = handle(&mut s, &mut store, cmd, &mut out).unwrap();
            assert_eq!(done, cmd == "2");
        }
        assert_eq!(s.form().values()["name"], Value::Text("水".into()));
        let transcript = String::from_utf8(out).unwrap();
        assert!(transcript.contains("换行，开关，关闭"));
        assert!(!transcript.contains('\x1b'));
    }
}
