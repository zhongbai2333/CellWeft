use cellweft_core::grid::{Metrics, Scene};

pub fn geometry(scene: &Scene, m: Metrics) {
    let mut occupied = std::collections::HashMap::new();
    let mut ids = std::collections::HashSet::new();
    for ink in &scene.ink {
        assert!(
            ink.rect.right() <= scene.cols && ink.rect.end() <= scene.rows,
            "{ink:?}"
        );
    }
    for n in &scene.nodes {
        let r = n.rect;
        assert!(ids.insert(&n.id), "duplicate {}", n.id);
        assert!(
            r.right() <= scene.cols && r.end() <= scene.rows && r.h > 0 && r.w > 0,
            "{m:?} {n:?}"
        );
        if n.intent.is_none() && !["button", "input", "number"].contains(&n.role) {
            continue;
        }
        assert!(r.w >= m.min_w && r.h >= usize::from(m.min_h), "{m:?} {n:?}");
        for y in r.y..r.end() {
            for x in r.x..r.right() {
                assert_eq!(occupied.insert((x, y), &n.id), None, "overlap with {n:?}");
            }
        }
    }
}
