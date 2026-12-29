//! Two routes, one draft, no host-specific navigation or task code.
use cellweft_core::prelude::*;

pub fn flow() -> Session {
    let home = Page::new(
        "dock",
        "值守日志",
        stack(blocks![
            lead("雾角灯塔"),
            paragraph("昨夜记录了 24 次潮位观测。"),
            link("open", "查看昨夜记录", "report"),
            show_if(
                |s| s.progress().is_none() && s.has_task_center(),
                command("recent", "导出记录", Intent::Tasks)
            ),
        ]),
    );
    let report = Page::new(
        "report",
        "昨夜记录",
        stack(blocks![
            lead("最高潮位  96 cm"),
            disclosure(
                "advanced",
                "导出选项",
                stack(blocks![
                    Field::stepper("hours", "时长", 6, 1, 24, "h").transient(),
                    Field::switch("notes", "附上值守笔记", true).transient(),
                ])
            ),
            show_if(
                |s| !s.pending("night"),
                live_primary("export", |s| format!(
                    "模拟导出最近 {} 小时",
                    s.form().number("hours").unwrap()
                ))
            ),
            show_if(
                |s| s.pending("night"),
                command("return", "回到日志", Intent::Home)
            ),
            note("导出期间可以返回。示例不会写文件。"),
        ]),
    );
    Session::pages("flow", [home, report])
        .unwrap()
        .brand("TIDELINE")
        .transitions(Transitions::default())
        .chrome(Chrome::minimal())
        .with_layout(centered(68))
        .try_on_form_button(|id, form| {
            if id != "export" {
                return Err("未知操作".into());
            }
            let hours = form.number("hours").unwrap();
            let notes = if form.flag("notes") == Some(true) {
                "含笔记"
            } else {
                "仅数据"
            };
            let mut step = 0;
            Ok(Response::Background(
                Background::new(format!("日志 {hours} h · {notes}"), move || {
                    step += 1;
                    if step < 100 {
                        Update::Progress(step)
                    } else {
                        Update::Done("模拟导出完成".into())
                    }
                })
                .key("night"),
            ))
        })
}
