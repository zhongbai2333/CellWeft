//! Exercise the public layout API without spawning windows or simulators.
//! Synthetic narrow terminal scenes below 24 columns test the layout engine.
//! The interactive Ratatui host itself requires a viewport of at least 24×6.
use cellweft_core::{
    grid::{Cells, Metrics, Scene, Surface},
    prelude::{Action, Intent, Session, Value},
};

fn separate(a: Cells, b: Cells) -> bool {
    a.right() <= b.x || b.right() <= a.x || a.end() <= b.y || b.end() <= a.y
}

fn check(scene: &Scene, metrics: Metrics, state: &str, terminal: bool) {
    let inside = |r: Cells| r.w > 0 && r.h > 0 && r.right() <= scene.cols && r.end() <= scene.rows;
    assert_eq!(scene.cols, metrics.cols);
    assert_eq!(
        scene.nodes.iter().filter(|n| n.level == Some(1)).count(),
        1,
        "{state} {metrics:?} terminal={terminal}"
    );
    for run in &scene.ink {
        assert!(
            inside(run.rect),
            "{state} {metrics:?} terminal={terminal} {run:?}"
        );
    }
    let mut targets = Vec::new();
    for node in &scene.nodes {
        let r = node.rect;
        assert!(
            inside(r),
            "{state} {metrics:?} terminal={terminal} {node:?}"
        );
        if matches!(node.role, "heading" | "label" | "read" | "status") {
            continue;
        }
        // Include disabled end stops. A stepper must not jump as a user
        // reaches the value where a button becomes available again.
        assert!(
            r.w >= metrics.min_w && r.h >= usize::from(metrics.min_h),
            "{state} {metrics:?} terminal={terminal} undersized {node:?}"
        );
        for &(other, area) in &targets {
            assert!(
                separate(r, area),
                "{state} {metrics:?} terminal={terminal} overlap {other} and {}",
                node.id
            );
        }
        targets.push((node.id.as_str(), r));
    }
}

#[test]
fn targets_stay_reachable_across_page_task_and_disclosure_states() {
    let mut surface = Surface::default();
    let mut audit = |s: &Session, state: &str| {
        // The continuous interval covers the transitions between one- and
        // two-line fields and the centered page's maximum width.
        for cols in (12..=75).chain([80, 96, 117, 118, 119, 140, 200, 320]) {
            for rows in [6, 8, 12, 24, 25, 40] {
                for (min_w, min_h) in [(1, 1), (6, 2), (4, 1), (8, 3)] {
                    if cols < 2 * min_w {
                        continue;
                    }
                    let m = Metrics {
                        cols,
                        rows,
                        min_w,
                        min_h,
                    };
                    check(surface.render(s, m, 0), m, state, false);
                    check(&Scene::terminal(s, m, 0), m, state, true);
                }
            }
        }
    };
    let mut s = shelf_check::application();
    let activate = |s: &mut Session, id: &str| s.send(Intent::on(id, Action::Activate)).unwrap();
    let set = |s: &mut Session, id: &str, n| {
        s.send(Intent::on(id, Action::Set(Value::Number(n))))
            .unwrap()
    };
    audit(&s, "home");
    s.submit("query", Value::Text("海".into())).unwrap();
    audit(&s, "results");
    activate(&mut s, "pick-71003");
    audit(&s, "detail");
    activate(&mut s, "more-71003");
    audit(&s, "expanded");
    set(&mut s, "from-71003", 7);
    set(&mut s, "to-71003", 2);
    activate(&mut s, "start-71003");
    audit(&s, "invalid range");
    set(&mut s, "to-71003", 9);
    activate(&mut s, "start-71003");
    audit(&s, "running");
    activate(&mut s, "again-71003");
    s.submit("query", Value::Text("71004".into())).unwrap();
    activate(&mut s, "start-71004");
    audit(&s, "queued");
    s.send(Intent::Tasks).unwrap();
    audit(&s, "tasks");
    s.send(Intent::Back).unwrap();
    s.send(Intent::InspectTask {
        ticket: s.progress().unwrap().ticket,
    })
    .unwrap();
    audit(&s, "inspect");
    s.send(Intent::Back).unwrap();
    while let Some(token) = s.task_token() {
        s.cancel(&token).unwrap();
    }
    s.send(Intent::TaskHistory).unwrap();
    audit(&s, "history");
}
