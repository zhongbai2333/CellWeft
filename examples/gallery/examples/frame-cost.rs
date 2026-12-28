//! Reproducible payload comparison. This measures Rust + JSON, not display
//! latency, platform decoding, GPU costs, or a promise about frame rates.
use cellweft::{
    Action, Intent, Value,
    surface::{FrameTime, Metrics, Surface},
};
use serde_json::{Value as Json, json, to_vec};
use std::time::Instant;

fn measure(tab: &str, metrics: Metrics) -> Json {
    let mut app = cellweft_catalog::gallery();
    app.send(Intent::on("view", Action::Set(Value::Text(tab.to_owned()))))
        .unwrap();
    let mut surface = Surface::default();
    let view = surface.render_at(&app, metrics, FrameTime::at(0));
    let version = view.version;
    let nodes = view.nodes.as_ptr();
    let (mut now, mut due) = (0, view.next_ms.unwrap());
    let mut full = 0;
    let mut delta = 0;
    let mut peak = 0;
    let mut costs = Vec::new();
    for _ in 0..180 {
        now += u64::from(due);
        let start = Instant::now();
        let change = surface
            .animate(&app, version, metrics, FrameTime::at(now))
            .unwrap();
        let update = to_vec(&change).unwrap().len();
        costs.push(start.elapsed().as_nanos());
        assert!(!change.layers.is_empty());
        due = change.next_ms.unwrap();
        delta += update;
        peak = peak.max(update);
        let frame = surface.scene().unwrap();
        full += to_vec(&frame).unwrap().len();
        assert_eq!(frame.nodes.as_ptr(), nodes);
        assert_eq!(frame.version, version);
    }
    let frozen = surface.render_at(&app, metrics, FrameTime::at(now).reduced(true));
    assert!(frozen.next_ms.is_none());
    costs.sort_unstable();
    json!({
        "panel": tab, "cols": metrics.cols, "rows": metrics.rows,
        "touch": metrics.touch_mode(), "updates": costs.len(), "elapsed_ms": now,
        "scene_bytes_total": full, "damage_bytes_total": delta, "peak_damage_bytes": peak,
        "damage_percent": 100. * delta as f64 / full as f64,
        "sample_and_encode_median_ns": costs[costs.len() / 2],
        "sample_and_encode_p95_ns": costs[costs.len() * 95 / 100],
    })
}

fn main() {
    let mut cases = Vec::new();
    for tab in ["home", "lab"] {
        for metrics in [
            Metrics::touch(38, 32),
            Metrics::pointer(148, 44),
            Metrics::pointer(240, 64),
        ] {
            cases.push(measure(tab, metrics));
        }
    }
    println!("{}", serde_json::to_string_pretty(&cases).unwrap());
}
