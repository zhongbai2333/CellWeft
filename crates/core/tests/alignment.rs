#![cfg(feature = "components")]

use cellweft_core::{
    grid::{Metrics, Scene, Surface},
    prelude::*,
};
use unicode_width::UnicodeWidthStr;

fn page() -> Session {
    Session::page(
        "align",
        "对齐",
        stack(blocks![
            prompt("query", "书名或编号", "", 40),
            primary("find", "查询"),
            button("library", "我的书架"),
            live_button("jobs", |_| "任务 12".into()),
            button("off", "离线").disabled(),
            button("item", "海风")
                .button_align(Align::Start)
                .compact_height(),
            disclosure("more", "更多", Field::switch("cover", "封面", true)),
            Field::stepper("count", "章节", 2, 1, 6, "")
        ]),
    )
    .unwrap()
    .chrome(Chrome::minimal())
    .with_layout(fullscreen())
}

fn glyph(scene: &Scene, id: &str, text: &str) -> Cells {
    let r = scene.region(id).unwrap().rect;
    scene
        .all_ink()
        .find(|ink| r.contains(ink.rect.x, ink.rect.y) && ink.text == text)
        .unwrap_or_else(|| panic!("{id} lacks {text}"))
        .rect
}

#[test]
fn action_labels_center_by_cell_width_while_prompts_and_lists_keep_their_edge() {
    let mut app = page().style(Style::default().control_padding(2));
    let mut surface = Surface::default();
    for w in [30, 31, 64, 105] {
        for id in ["query", "library", "jobs"] {
            app.send(Intent::on(id, Action::Focus)).unwrap();
            for m in [Metrics::pointer(w, 32), Metrics::touch(w, 32)] {
                let terminal = Scene::terminal(&app, m, 0);
                for scene in [&terminal, surface.render(&app, m, 0)] {
                    for (action, first) in [
                        ("field:find", "查"),
                        ("field:library", "我"),
                        ("field:jobs", "任"),
                        ("field:off", "离"),
                    ] {
                        let node = scene.region(action).unwrap();
                        let start = glyph(scene, action, first).x;
                        let left = start - node.rect.x;
                        let right = node.rect.right() - start - node.label.width() as u16;
                        assert!(left.abs_diff(right) <= 1, "{action} {w}: {left} vs {right}");
                    }
                    assert_eq!(glyph(scene, "field:query", "书").x, 4);
                    assert_eq!(glyph(scene, "field:item", "海").x, 4);
                    assert_eq!(glyph(scene, "field:more", "▸").x, 4);
                    assert!(scene.region("field:off").unwrap().disabled);
                }
            }
        }
    }
}

#[test]
fn alignment_overrides_compose_and_wrapped_labels_fill_their_rows() {
    let app = Session::page(
        "override",
        "按钮",
        stack(blocks![
            primary("first", "继续"),
            button("last", "保存").button_align(Align::End),
            button("multi", "一二三四五六七八九十").button_align(Align::Center)
        ]),
    )
    .unwrap()
    .chrome(Chrome::minimal())
    .with_layout(fullscreen())
    .style(
        Style::default()
            .density(Density::Comfortable)
            .button_align(Align::Start),
    );
    let m = Metrics::pointer(24, 20);
    let mut surface = Surface::default();
    let tty = Scene::terminal(&app, m, 0);
    for scene in [&tty, surface.render(&app, m, 0)] {
        assert_eq!(glyph(scene, "field:first", "继").x, 3);
        assert_eq!(glyph(scene, "field:last", "存").right(), 21);
        let label = scene.region("field:multi").unwrap();
        assert_eq!(label.rect.h, 2);
        assert_eq!(glyph(scene, "field:multi", "一").y, label.rect.y);
        assert_eq!(
            glyph(scene, "field:multi", "十"),
            Cells::new(11, label.rect.y + 1, 2, 1)
        );
        assert_eq!(label.label, "一二三四五六七八九十");
    }
}

#[test]
fn comfortable_controls_pad_both_sides_without_shrinking_touch_targets() {
    let mut surface = Surface::default();
    for density in [Density::Auto, Density::Compact, Density::Comfortable] {
        let app = page().style(Style::default().density(density));
        for m in [Metrics::pointer(80, 36), Metrics::touch(40, 36)] {
            let tty = Scene::terminal(&app, m, 0);
            for (scene, terminal) in [(&tty, true), (surface.render(&app, m, 0), false)] {
                for id in [
                    "field:query",
                    "field:find",
                    "field:library",
                    "field:off",
                    "field:more",
                    "field:item",
                    "dec:count",
                    "field:count",
                    "inc:count",
                ] {
                    let node = scene.region(id).unwrap();
                    let h = if density == Density::Comfortable && id != "field:item" {
                        if terminal { 3 } else { 2 }
                    } else {
                        usize::from(m.min_h)
                    };
                    let r = node.rect;
                    assert_eq!(r.h, h, "{id} {m:?}");
                    let face = scene
                        .all_ink()
                        .find(|ink| {
                            ink.text.is_empty()
                                && ink.rect.x == r.x
                                && ink.rect.y == r.y
                                && ink.rect.w == r.w
                        })
                        .unwrap_or_else(|| panic!("missing face of {id}"))
                        .rect;
                    assert_eq!(face.h, if terminal && h == 2 { 1 } else { h });
                    let mut ink = scene
                        .all_ink()
                        .filter(|ink| !ink.text.is_empty() && r.contains(ink.rect.x, ink.rect.y))
                        .peekable();
                    assert!(ink.peek().is_some(), "{id}");
                    for run in ink {
                        assert_eq!((run.rect.y, run.rect.h), (r.y, r.h), "{id}");
                    }
                }
            }
        }
    }
}
