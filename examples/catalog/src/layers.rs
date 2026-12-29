//! An offline, deliberately paced example. A real app would report the
//! measured loader state or skip startup entirely on a cache hit.
use cellweft_core::prelude::*;

const BEACON: Art = Art {
    frames: &[
        "       ◇\n      ╱ ╲\n      │ │\n  ≋≋≋ ╧═╧ ≋≋≋",
        "   ─── ◇ ───\n      ╱ ╲\n      │ │\n  ≋≋≋ ╧═╧ ≋≋≋",
        " ───── ◆ ─────\n      ╱ ╲\n      │ │\n  ≋≋≋ ╧═╧ ≋≋≋",
    ],
};

pub fn layers() -> Session {
    let mut app = Session::page(
        "layers",
        "灯塔交接",
        stack(blocks![
            lead("雾角灯塔"),
            paragraph("夜班已结束，24 条观测记录待交接。"),
            Field::choice(
                "dock",
                "提醒位置",
                "right",
                [
                    ("right", "右上角"),
                    ("left", "左上角"),
                    ("bottom", "底部居中")
                ]
            )
            .transient(),
            primary("review", "检查交接单"),
            Field::button("ping", "试发提醒"),
            note("本地演示 · 无需联网，不会发送真实消息。"),
        ]),
    )
    .unwrap()
    .brand("TIDELINE")
    .chrome(Chrome::minimal())
    .with_layout(centered(64))
    .overlays(OverlayStyle::default().width(40))
    .transitions(Transitions::default().page(0))
    .on_form_button(|id, form| {
        let dock = match form.text("dock") {
            Some("left") => Dock::TopLeft,
            Some("bottom") => Dock::Bottom,
            _ => Dock::TopRight,
        };
        match id {
            "review" => Response::Popup(
                Popup::new("确认交接")
                    .body("雾角灯塔 · 夜班\n24 条记录，最高潮位 96 cm。")
                    .command("完成交接", "confirm"),
            ),
            "confirm" => Response::Toast(Toast::success("交接单已确认").at(dock)),
            _ => Response::Toast(Toast::info("提醒已送达").group("ping").at(dock)),
        }
    });
    let mut batch = 0;
    app.startup(
        Splash::new("雾角灯塔")
            .status("模拟读取值守日志")
            .art(BEACON)
            .interval(150),
        Background::new("读取日志", move || {
            batch += 1;
            if batch < 25 {
                Update::Progress(batch * 4)
            } else {
                Update::Done("日志就绪".into())
            }
        }),
    )
    .unwrap();
    app
}
