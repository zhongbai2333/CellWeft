//! Linear transcript, no terminal modes, cursor positioning or color.
use cellweft_core::{Action, Control, Form};
use std::io::{self, BufRead, Write};

fn describe(form: &Form) -> String {
    let field = form.current();
    let value = match field.control {
        Control::Switch(on) => format!("开关，{}", if on { "开启" } else { "关闭" }),
        Control::Stepper { value, max, unit } => format!("{value} {unit}，范围 0 到 {max}"),
    };
    format!(
        "第 {} 项，共 {} 项。{}，{}。",
        form.focus() + 1,
        form.fields().len(),
        field.label,
        value
    )
}

pub fn run(form: &mut Form, input: impl BufRead, mut out: impl Write) -> io::Result<()> {
    writeln!(
        out,
        "CellWeft 样式。输入 n 下一项，p 上一项，+ 增加或开启，- 减少或关闭，t 切换开关，回车重读，q 退出。"
    )?;
    writeln!(out, "{}", describe(form))?;
    out.flush()?;
    for line in input.lines() {
        let action = match line?.trim() {
            "n" => Some(Action::Next),
            "p" => Some(Action::Previous),
            "+" => Some(Action::Increase),
            "-" => Some(Action::Decrease),
            "t" => Some(Action::Toggle),
            "q" => break,
            "" => None,
            _ => {
                writeln!(out, "未知操作。请输入 n、p、+、-、t 或 q。")?;
                out.flush()?;
                continue;
            }
        };
        if let Some(action) = action
            && !form.dispatch(action)
        {
            write!(out, "未改变。")?;
        }
        writeln!(out, "{}", describe(form))?;
        out.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linear_and_direct_actions_agree() {
        let mut form = super::super::settings();
        let mut output = Vec::new();
        run(&mut form, &b"+\nn\nt\nq\nn\n"[..], &mut output).unwrap();
        let mut expected = super::super::settings();
        for action in [Action::Increase, Action::Next, Action::Toggle] {
            expected.dispatch(action);
        }
        assert_eq!(form.fields(), expected.fields());
        assert_eq!(form.focus(), expected.focus());
        let transcript = String::from_utf8(output).unwrap();
        assert!(transcript.contains("标题加粗，开关，关闭"));
        assert!(!transcript.contains('\x1b'));
    }
}
