//! Two authors' choices for the same lamp. The fields, readings, units and
//! commands are shared. Their grouping and order come from the task.
use super::gallery::{PALETTES, beam, load, power, radius, signal, tide};
use cellweft_core::prelude::*;

fn status() -> Block {
    live_text(|s| {
        let sweep = if s.form().flag("sweep") == Some(true) {
            "正在扫光"
        } else {
            "扫光暂停"
        };
        let tint = match s.form().text("tint") {
            Some("ice") => "冰蓝",
            Some("jade") => "青绿",
            _ => "琥珀",
        };
        lead(format!("雾角灯塔  {tint}\n{sweep}")).tone(Tone::Positive)
    })
}

fn response() -> Block {
    // Reflow entire readings. The last digit and unit belong together.
    grid(
        2,
        16,
        [
            caption(Tone::Foreground, |s| format!("照明半径 {} m", radius(s))),
            caption(Tone::Foreground, |s| format!("电池负载 {}%", load(s))),
        ],
    )
}

fn signal_controls() -> Block {
    section(
        "信号设置",
        blocks![Field::switch("sweep", "灯塔扫光", true), signal(),],
    )
}

fn base_style() -> Style {
    Style::default()
        .gap(5, 1)
        .border(Border::Rounded)
        .symbols(Symbols {
            section: "//",
            rule: ' ',
            ..Symbols::default()
        })
}

fn page(id: &str, title: &str, layout: Composition<impl Into<Block>>) -> Session {
    layout
        .build(id, title)
        .expect("unique controls")
        .brand("Tideline")
        .themes(PALETTES)
        .hierarchy(Hierarchy {
            subsection: Some(TextStyle {
                marker: "·",
                ..TextStyle::note()
            }),
            ..Hierarchy::quiet()
        })
        .cues(Cues {
            action: Tone::Foreground,
            selected: Tone::Foreground,
            ..Cues::default()
        })
        .style(base_style())
}

/// Put the live reading and its context ahead of the tools.
pub fn monitor() -> Session {
    let reading = frame(stack(blocks![
        status(),
        split(readout("光束强度", "%", power), response()).minimums(20, 16),
    ]))
    .padding(1, 1)
    .tone(Tone::Muted);
    let tools = section("调节灯光", blocks![beam(), signal_controls()]);
    // A short terminal follows the first input. Keep the summary and the
    // stepper close enough to see together, then show the longer history.
    let body = Composition::monitor(reading, tools)
        .minimums(40, 40)
        .after(tide(Tone::Muted));
    page("monitor", "值守概览", body)
        .style(base_style().focus(Tone::Foreground))
        .responsive(|m, page| {
            if m.rows < 27 {
                page.style.row_gap = 0;
            }
            if m.rows < 24 {
                page.layout = fullscreen();
                page.style.border = Border::None;
            }
        })
}

/// Start with the adjustable quantity and show the result next to it.
pub fn adjust() -> Session {
    let control = frame(stack(blocks![
        beam().style(FieldStyle {
            bold: true,
            ..FieldStyle::default()
        }),
        response(),
    ]))
    .padding(1, 1)
    .tone(Tone::Accent);
    let context = stack([status(), tide(Tone::Muted)]);
    page(
        "adjust",
        "调节灯光",
        Composition::editor(stack([control.into(), signal_controls()]), context).minimums(44, 36),
    )
    .responsive(|m, page| {
        if m.rows < 24 {
            page.style.row_gap = 0;
        }
    })
    .field_cues(
        "power",
        Cues {
            action: Tone::Accent,
            ..Cues::default()
        },
    )
}
