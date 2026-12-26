//! Line-oriented host. The terminal stays in cooked mode and output only
//! appends. No status animation, cursor motion or terminal escape sequences.
use crate::{Action, Control, DialogKind, Intent, Session, Signal, Value, storage::Store};
use std::io::{self, BufRead, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const HELP: &str = "n 下一项，p 上一项，list 列表，go 标识 跳转，/关键词 查找，+ 增加或开启，- 减少或关闭，t 切换，set 内容 填写，run 执行，空行重读。对话框内输入序号或 run 确认，back 返回。save 保存，discard 放弃，undo 撤销，redo 重做，status 进度，cancel 取消任务，retry 重试，theme 切换主题，art 字符画，motion 动态效果，q 退出，? 帮助。";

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
        return "没有可操作项。".into();
    };
    let value = match &field.control {
        Control::Switch { .. } => format!("开关，{}", field.control.formatted()),
        Control::Stepper { min, max, .. } => {
            format!("{}，范围 {min} 到 {max}", field.control.formatted())
        }
        Control::Text { value, limit } => format!(
            "文本，{}，最多 {limit} 个字符",
            if value.is_empty() { "空" } else { value }
        ),
        Control::Choice { .. } => format!("单选，{}，输入 run 展开选项", field.control.formatted()),
        Control::Button => "按钮，输入 run 执行".into(),
    };
    let mut msg = format!(
        "第 {} 项，共 {} 项。{}，{}。",
        s.form().focus_index().unwrap() + 1,
        s.form().fields().len(),
        field.label,
        value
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
        let mut group = "";
        for (i, f) in s.form().fields().iter().enumerate() {
            if s.layout().is_some() && f.group != group {
                group = &f.group;
                if !group.is_empty() {
                    writeln!(out, "{group}。")?;
                }
            }
            let mode = if f.disabled {
                "，禁用"
            } else if f.read_only {
                "，只读"
            } else {
                ""
            };
            writeln!(
                out,
                "{}，{}，{}，{}{}",
                i + 1,
                f.id,
                f.label,
                f.control.formatted(),
                mode
            )?;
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
        _ if cmd.starts_with("go ") => Intent::on(cmd[3..].trim(), Action::Focus),
        _ if cmd == "set" || cmd.starts_with("set ") => {
            return set(s, line.trim_start().strip_prefix("set ").unwrap_or(""));
        }
        _ => return Err("未知操作。输入 ? 查看帮助。"),
    })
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
    match cmd {
        "?" | "help" => writeln!(out, "{HELP}")?,
        "list" => list(s, out)?,
        "status" => {
            if let Some(job) = s.progress() {
                writeln!(out, "{}，进度 {}%。", job.name, job.percent)?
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
                Ok(intent) => match s.send(intent) {
                    Err(e) => writeln!(out, "{e}")?,
                    Ok(Signal::BeginEdit) => writeln!(out, "使用 set 加空格和内容填写当前项。")?,
                    Ok(sig) => {
                        if store.handle(s, sig) {
                            writeln!(out, "已退出。")?;
                            return Ok(true);
                        }
                        if s.notice().serial != before {
                            writeln!(out, "{}", s.notice().text)?;
                        }
                        if s.notice().serial == before || s.dialog().is_some() {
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

pub(crate) fn run(s: &mut Session, store: &mut Store) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(8);
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut out = io::stdout().lock();
    writeln!(out, "{}。线性模式。{HELP}", s.title())?;
    if let Some(title) = s.panel_title() {
        writeln!(out, "输入 view 打开“{title}”，输入 back 返回。")?;
    }
    if s.notice().serial > 0 {
        writeln!(out, "{}", s.notice().text)?;
    }
    writeln!(out, "{}", describe(s))?;
    out.flush()?;
    let mut tick = Instant::now();
    let interval = Duration::from_millis(90);
    loop {
        let line = if let Some(job) = s.progress() {
            // Repeated status requests cannot postpone work indefinitely.
            let left = interval.saturating_sub(tick.elapsed());
            if left.is_zero() {
                let serial = s.notice().serial;
                let ticket = job.ticket;
                let _ = s.advance(ticket);
                tick = Instant::now();
                if s.notice().serial != serial {
                    writeln!(out, "{}", s.notice().text)?;
                    out.flush()?;
                }
                continue;
            }
            match rx.recv_timeout(left) {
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
