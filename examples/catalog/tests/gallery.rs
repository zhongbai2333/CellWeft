#![cfg(feature = "gallery")]
use cellweft_catalog::gallery;
use cellweft_core::{
    Action, Intent, Value,
    grid::{Cells, FrameTime, Metrics, Scene, Surface},
};
use std::collections::HashSet;

fn contains(a: Cells, b: Cells) -> bool {
    a.x <= b.x && a.y <= b.y && a.right() >= b.right() && a.end() >= b.end()
}
fn check(d: &Scene, m: Metrics) {
    let doc = Cells::new(0, 0, d.cols, d.rows);
    let mut ids = HashSet::new();
    let mut active = Vec::<Cells>::new();
    for region in &d.nodes {
        assert!(ids.insert(&region.id), "duplicate {}", region.id);
        assert!(contains(doc, region.rect), "{m:?} {region:?}");
        if region.intent.is_none() {
            continue;
        }
        let r = region.rect;
        assert!(r.w >= m.min_w && r.h >= m.min_h.into(), "{m:?} {region:?}");
        assert!(
            active
                .iter()
                .all(|a| a.right() <= r.x || a.x >= r.right() || a.end() <= r.y || a.y >= r.end()),
            "overlap {m:?} {region:?}"
        );
        active.push(r);
    }
    assert!(d.region(&d.focus).is_some(), "{m:?} missing {}", d.focus);
    assert!(d.all_ink().all(|g| contains(doc, g.rect)));
    for layer in &d.layers {
        assert!(contains(doc, layer.rect));
        assert!(
            layer.ink.iter().all(|g| contains(layer.rect, g.rect)),
            "{m:?} {layer:?}"
        );
    }
}
#[test]
fn four_panels_keep_semantic_targets_at_all_breakpoints() {
    let mut s = gallery();
    let mut surface = Surface::default();
    let mut clock = 0;
    for key in ["home", "stations", "log", "lab"] {
        s.send(Intent::on("view", Action::Set(Value::Text(key.into()))))
            .unwrap();
        assert!(!s.dirty() && !s.can_undo());
        for (min_w, min_h) in [(1, 1), (6, 2), (5, 1), (8, 3)] {
            for cols in ((min_w * 2).max(12)..=95).chain([117, 118, 119, 150, 200, 280, 500]) {
                let m = Metrics {
                    cols,
                    rows: match cols % 4 {
                        0 => 9,
                        1 => 18,
                        2 => 28,
                        _ => 43,
                    },
                    min_w,
                    min_h,
                };
                let scene = surface.render_at(&s, m, FrameTime::at(clock));
                check(scene, m);
                clock += 200;
            }
        }
    }
    s.send(Intent::Motion).unwrap();
    s.send(Intent::Art).unwrap();
    assert!(
        surface
            .render_at(&s, Metrics::touch(32, 22), FrameTime::at(clock))
            .next_ms
            .is_none()
    );
}

#[test]
fn tall_tablet_keeps_the_reflection_local_and_the_switch_stable() {
    let mut s = gallery();
    let mut surface = Surface::default();
    let m = Metrics::touch(110, 54);
    let first = surface.render_at(&s, m, FrameTime::at(0));
    check(first, m);
    let beacon = first.region("field:sweep").unwrap().rect;
    assert_eq!(beacon.h, 21);
    let version = first.version;
    assert_eq!(first.next_ms, Some(120));
    let changes = surface.animate(&s, version, m, FrameTime::at(120)).unwrap();
    assert_eq!(changes.layers.len(), 1);
    assert_eq!(changes.layers[0].rect.h, 3);
    let changes = surface.animate(&s, version, m, FrameTime::at(400)).unwrap();
    assert!(
        changes
            .layers
            .iter()
            .any(|l| l.rect.h == 2 && contains(beacon, l.rect))
    );
    s.send(Intent::on("sweep", Action::Toggle)).unwrap();
    let paused = surface.render_at(&s, m, FrameTime::at(1100));
    assert_eq!(paused.region("field:sweep").unwrap().rect, beacon);
    assert_eq!(paused.next_ms, None);
    let compact = surface.render_at(&s, Metrics::touch(38, 32), FrameTime::at(1200));
    assert!(compact.region("field:sweep").unwrap().rect.h < beacon.h);
}

#[test]
fn two_tasks_share_the_model_but_change_reading_order() {
    use cellweft_catalog::{adjust, monitor};
    let mut watch = monitor();
    let mut tune = adjust();
    let mut ui = Surface::default();
    assert_eq!(watch.form().values(), tune.form().values());
    for (monitoring, session) in [(true, &mut watch), (false, &mut tune)] {
        for cols in (12..=100).chain([117, 118, 119, 180, 320]) {
            for m in [Metrics::touch(cols, 26), Metrics::pointer(cols, 32)] {
                for tty in [true, false] {
                    let d = if tty {
                        ui.terminal_at(session, m, FrameTime::at(0))
                    } else {
                        ui.render_at(session, m, FrameTime::at(0))
                    };
                    check(d, m);
                    let status = d
                        .nodes
                        .iter()
                        .position(|n| n.role == "read" && n.label.contains("正在扫光"))
                        .unwrap();
                    let power = d.nodes.iter().position(|n| n.id == "inc:power").unwrap();
                    assert_eq!(status < power, monitoring);
                    assert_eq!(d.focus, "field:power");
                    assert!(d.region("undo").is_none());
                    assert!(d.region("find").is_some());
                    // The terminal toolbar is one row. Two six-cell keys
                    // plus a gutter do not fit at twelve columns. The
                    // palette and Ctrl+S are still available there.
                    if !tty || cols >= 16 {
                        assert!(d.region("save").is_some(), "{m:?} tty={tty}");
                    }
                }
            }
        }
        session.send(Intent::on("power", Action::Increase)).unwrap();
        session.send(Intent::on("sweep", Action::Toggle)).unwrap();
        session
            .send(Intent::on("tint", Action::Set(Value::Text("ice".into()))))
            .unwrap();
        let d = ui.render(session, Metrics::touch(40, 30), 0);
        for snippet in ["扫光暂停", "冰蓝", "1078 m", "73%"] {
            assert!(
                d.nodes
                    .iter()
                    .any(|n| n.role == "read" && n.label.contains(snippet)),
                "{snippet}"
            );
        }
        for _ in 0..3 {
            session.send(Intent::Undo).unwrap();
        }
        assert!(!session.dirty());
    }
    assert_eq!(watch.form().values(), tune.form().values());
}

#[test]
fn short_touch_gallery_keeps_the_first_adjustment_above_the_footer() {
    let s = gallery();
    let mut ui = Surface::default();
    for cols in 32..=96 {
        for rows in 23..=35 {
            let m = Metrics::touch(cols, rows);
            let d = ui.render(&s, m, 0);
            let available = usize::from(rows) - d.footer;
            assert_eq!(
                d.region("widget:view:home").unwrap().rect.y,
                d.region("widget:view:lab").unwrap().rect.y,
                "{m:?}"
            );
            for id in ["field:sweep", "dec:power", "field:power", "inc:power"] {
                let r = d.region(id).unwrap().rect;
                assert!(r.h >= usize::from(m.min_h));
                assert!(r.w >= m.min_w);
                assert!(
                    r.end() <= available,
                    "{m:?}: {id} ends at {} > {available}",
                    r.end()
                );
            }
        }
    }
}
