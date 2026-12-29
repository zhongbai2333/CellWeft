#![cfg(feature = "motion")]
#[cfg(any(feature = "art", feature = "widgets"))]
use cellweft_core::Intent;
use cellweft_core::{
    grid::{Event, FrameTime, Metrics, Surface},
    prelude::*,
};
use std::{cell::Cell, rc::Rc};

#[test]
fn timelines_end_without_polling_and_sample_at_absolute_time() {
    let a = Animation::new(300)
        .delay(50)
        .interval(50)
        .repeat(Repeat::Times(2));
    assert_eq!(a.sample(0, false).next_ms, Some(50));
    assert_eq!(a.sample(200, false).progress, 0.5);
    assert_eq!(a.sample(350, false).iteration, 1);
    assert_eq!(a.sample(649, false).next_ms, Some(1));
    assert_eq!(a.sample(650, false).next_ms, None);
    assert!(a.sample(u64::MAX, false).finished);
    assert_eq!(a.sample(0, true).progress, 1.);
    assert_eq!(a.sample(1, true).next_ms, None);
    let b = Animation::new(200).repeat(Repeat::PingPong);
    assert_eq!(b.sample(250, false).progress, 0.75);
    assert_eq!(b.sample(100, false).color(0xff0000, 0x0000ff), 0x800080);
    for curve in [
        Ease::In,
        Ease::Linear,
        Ease::Out,
        Ease::Smooth,
        Ease::Steps(5),
        Ease::InOut,
    ] {
        assert_eq!(curve.apply(0.), 0.);
        assert_eq!(curve.apply(1.), 1.);
        for n in 1..=50 {
            assert!(curve.apply((n - 1) as f32 / 50.) <= curve.apply(n as f32 / 50.));
        }
    }
}
struct Animated(Rc<Cell<u32>>);
impl Widget for Animated {
    fn draw(&self, _: &Context<'_>, p: &mut Painter<'_>) {
        self.0.set(self.0.get() + 1);
        p.animate(Animation::new(200).interval(100), |p, s| {
            p.text(0, 0, if s.finished { "done" } else { "busy" }, Tone::Accent);
            assert!(!p.target(p.bounds(), Target::new("moving", "移动", Action::Activate)));
        });
        p.animate(Animation::new(400).interval(200), |p, s| {
            p.text(8, 0, if s.finished { "!" } else { "." }, Tone::Positive)
        });
    }
}
#[test]
fn only_due_planes_repaint_without_relayout_or_semantics() {
    let calls = Rc::new(Cell::new(0));
    let mut s = Session::page(
        "kit",
        "动画",
        stack([
            widget(Animated(calls.clone())),
            Field::switch("s", "开关", false).into(),
        ]),
    )
    .unwrap();
    let mut ui = Surface::default();
    let m = Metrics::pointer(120, 40);
    let first = ui.render_at(&s, m, FrameTime::at(25));
    let (v, focus) = (first.version, first.focus.clone());
    let nodes = first.nodes.as_ptr();
    let bytes = serde_json::to_vec(first).unwrap().len();
    assert_eq!(first.next_ms, Some(100));
    let early = ui.render_at(&s, m, FrameTime::at(124));
    assert!(early.damage().layers.is_empty());
    assert_eq!(early.next_ms, Some(1));
    let update = ui.render_at(&s, m, FrameTime::at(125));
    assert_eq!(update.damage().layers.len(), 1);
    assert_eq!(update.nodes.as_ptr(), nodes);
    assert_eq!(update.version, v);
    let patch = serde_json::to_vec(&update.damage()).unwrap();
    assert!(patch.len() * 5 < bytes);
    println!("full={} bytes, patch={} bytes", bytes, patch.len());
    let mid = ui.render_at(&s, m, FrameTime::at(225));
    assert_eq!(mid.damage().layers.len(), 2);
    assert_eq!(mid.next_ms, Some(200));
    assert_eq!(calls.get(), 1);
    let wide = ui.render_at(&s, Metrics::pointer(180, 40), FrameTime::at(300));
    assert_eq!(wide.next_ms, Some(125));
    assert_eq!(calls.get(), 2);
    let old = wide.version;
    let finished = ui.render_at(&s, Metrics::pointer(180, 40), FrameTime::at(425));
    assert!(!finished.animated);
    assert_eq!(finished.next_ms, None);
    assert_eq!(finished.focus, focus);
    assert_eq!(finished.damage().layers.len(), 1);
    ui.dispatch(&mut s, Event::new(old, "field:s")).unwrap();
    assert!(s.dirty());
    let reduced = ui.render_at(&s, m, FrameTime::at(500).reduced(true));
    assert!(!reduced.animated);
    assert!(reduced.all_ink().any(|i| i.text == "done"));
    assert!(
        !ui.render_at(&s, m, FrameTime::at(700).reduced(true))
            .animated
    );
}
#[cfg(feature = "widgets")]
#[test]
fn tweens_retarget_from_visible_value_and_reduced_motion_snaps_to_target() {
    let bar = progress_with("进度", |s| match s.form().get("v").unwrap().control {
        Control::Stepper { value, .. } => value as u8,
        _ => 0,
    })
    .animate(Tween::new(200).ease(Ease::Linear));
    let mut s = Session::page(
        "bar",
        "进度",
        stack([
            Block::from(bar),
            Field::slider("v", "比例", 0, 0, 100, "%").into(),
        ]),
    )
    .unwrap();
    let mut ui = Surface::default();
    let m = Metrics::pointer(80, 24);
    let at = |ui: &mut Surface, s: &Session, t: u64| {
        let a = ui.render_at(s, m, FrameTime::at(t));
        let val = a.layers[0]
            .ink
            .iter()
            .find(|r| r.text.contains('%'))
            .unwrap()
            .text
            .clone();
        (a.animated, val)
    };
    assert_eq!(at(&mut ui, &s, 0), (false, "0%".to_string()));
    s.send(Action::Set(Value::Number(100))).unwrap();
    assert_eq!(at(&mut ui, &s, 10).1, "0%");
    assert_eq!(at(&mut ui, &s, 110).1, "50%");
    s.send(Action::Set(Value::Number(10))).unwrap();
    assert_eq!(at(&mut ui, &s, 110).1, "50%");
    assert_eq!(at(&mut ui, &s, 210).1, "30%");
    s.send(Intent::Motion).unwrap();
    assert_eq!(at(&mut ui, &s, 220), (false, "10%".to_string()));
}
#[cfg(feature = "art")]
#[test]
fn sprite_and_legacy_posters_are_static_when_suppressed() {
    let clip = sprite(["*", " B", "  C"])
        .playback(Playback::Once)
        .interval(100)
        .play_when("play", Value::Flag(true));
    let mut s = Session::page(
        "c",
        "角色",
        stack([
            Block::from(clip),
            Field::switch("play", "播放", true).into(),
        ]),
    )
    .unwrap();
    let m = Metrics::pointer(60, 25);
    let mut ui = Surface::default();
    let first = ui.render_at(&s, m, FrameTime::at(0));
    let x = first.layers[0].ink[0].rect.x;
    assert_eq!(first.next_ms, Some(100));
    let b = ui.render_at(&s, m, FrameTime::at(100));
    assert_eq!(b.layers[0].ink[0].rect.x, x + 1);
    let c = ui.render_at(&s, m, FrameTime::at(200));
    assert_eq!(c.layers[0].ink[0].rect.x, x + 2);
    assert!(!c.animated);
    s.send(Action::Toggle).unwrap();
    assert_eq!(ui.render_at(&s, m, FrameTime::at(220)).next_ms, None);
    s.send(Action::Toggle).unwrap();
    assert_eq!(ui.render_at(&s, m, FrameTime::at(250)).next_ms, Some(100));
    s.send(Intent::Art).unwrap();
    assert!(ui.render_at(&s, m, FrameTime::at(300)).layers.is_empty());
    let mut old = Session::new("a", "旧版", vec![Field::switch("k", "键", true)])
        .unwrap()
        .artwork(Art {
            frames: &["one", "two"],
        });
    let wide = Metrics::pointer(160, 40);
    assert_eq!(
        ui.render_at(&old, wide, FrameTime::at(0)).next_ms,
        Some(500)
    );
    assert_eq!(
        ui.render_at(&old, wide, FrameTime::at(500)).layers[0].ink[0].text,
        "two"
    );
    old.send(Intent::Motion).unwrap();
    let d = ui.render_at(&old, wide, FrameTime::at(750));
    assert!(!d.animated);
    assert!(d.all_ink().any(|g| g.text == "one"));
}

#[test]
fn transitions_do_not_hide_buttons_or_leave_stale_text_after_switching() {
    for effect in [
        Effect::Slide,
        Effect::Dissolve,
        Effect::Reveal,
        Effect::Typewriter,
        Effect::Fade,
    ] {
        let body = stack([
            when("more", Value::Flag(false), paragraph("青年与海 & e\u{301}")),
            when("more", Value::Flag(true), paragraph("下雨了 👨‍👧‍👧")),
            Field::button("done", "知道了").into(),
        ]);
        let mut s = Session::page(
            "demo",
            "文章",
            stack([
                Block::from(Field::switch("more", "继续", false)),
                transition(body)
                    .enter(effect)
                    .exit(effect)
                    .duration(200)
                    .watch("more")
                    .into(),
            ]),
        )
        .unwrap();
        let mut ui = Surface::default();
        let m = Metrics::touch(28, 18);
        let first = ui.render_at(&s, m, FrameTime::at(0));
        assert!(first.animated);
        let continuous = matches!(effect, Effect::Fade | Effect::Slide);
        assert_eq!(first.next_ms, Some(if continuous { 17 } else { 34 }));
        let mid = ui.render_at(&s, m, FrameTime::at(100));
        let halfway = mid.all_ink().find(|g| g.text == "海").cloned();
        let ready = ui.render_at(&s, m, FrameTime::at(200));
        let end = ready.all_ink().find(|g| g.text == "海").unwrap();
        match effect {
            Effect::Slide => assert_eq!(halfway.unwrap().rect.x, end.rect.x + 4),
            Effect::Fade => assert_eq!(
                halfway.unwrap().color,
                cellweft_core::animation::mix(ready.theme.background, end.color, 0.75)
            ),
            _ => {}
        }
        assert!(!ready.animated);
        s.send(Action::Toggle).unwrap();
        let swapped = ui.render_at(&s, m, FrameTime::at(205));
        assert!(swapped.animated);
        let button = swapped.region("field:done").unwrap().rect;
        for ms in [205, 245, 285, 325, 365, 405] {
            let d = ui.render_at(&s, m, FrameTime::at(ms));
            assert_eq!(d.region("field:done").unwrap().rect, button);
            assert!(
                d.layers
                    .iter()
                    .flat_map(|l| &l.ink)
                    .all(|g| g.rect.end() <= button.y)
            );
            assert!(d.ink.iter().any(|g| g.text == "知"));
            assert!(
                d.all_ink()
                    .all(|g| g.rect.end() <= d.rows && g.rect.right() <= d.cols)
            );
        }
        let d = ui.scene().unwrap();
        assert!(!d.animated);
        assert!(!d.all_ink().any(|g| g.text == "海"));
        assert!(d.all_ink().any(|g| g.text == "雨"));
    }
}

#[test]
fn timed_paint_is_bounded_and_ticks_are_scoped_to_the_presented_page() {
    let paint = drawing(3, "时钟", |_, p| {
        p.animate_in(
            Cells::new(1, 1, 4, 1),
            Animation::new(200).interval(40),
            |p, t| {
                assert_eq!(p.bounds(), Cells::new(0, 0, 4, 1));
                p.text(
                    0,
                    0,
                    if t.finished {
                        "done"
                    } else {
                        "a very long line"
                    },
                    Tone::Positive,
                );
                p.text(1, 1, "unsafe", Tone::Accent);
            },
        );
    });
    let mut s = Session::page(
        "clock",
        "时间",
        stack(blocks![paint, Field::switch("b", "变更", false)]),
    )
    .unwrap();
    let mut ui = Surface::default();
    let m = Metrics::pointer(200, 40);
    let v = ui.render_at(&s, m, FrameTime::at(100)).version;
    let damage = |ui: &mut Surface, s: &Session, v, m, t| {
        ui.animate(s, v, m, FrameTime::at(t))
            .map(|d| (d.next_ms, d.layers.len()))
    };
    assert_eq!(damage(&mut ui, &s, v, m, 110), Some((Some(30), 0)));
    assert_eq!(damage(&mut ui, &s, v, m, 80), Some((Some(30), 0)));
    assert_eq!(damage(&mut ui, &s, v + 1, m, 140), None);
    assert_eq!(damage(&mut ui, &s, v, Metrics::touch(40, 20), 140), None);
    assert_eq!(damage(&mut ui, &s, v, m, 140), Some((Some(40), 1)));
    let layer = &ui.scene().unwrap().layers[0];
    assert_eq!(layer.rect.w, 4);
    assert!(
        layer
            .ink
            .iter()
            .all(|i| i.rect.right() <= layer.rect.right() && i.rect.y == layer.rect.y)
    );
    assert_eq!(damage(&mut ui, &s, v, m, 340), Some((None, 1)));
    assert_eq!(damage(&mut ui, &s, v, m, 380), Some((None, 0)));
    s.send(Action::Toggle).unwrap();
    assert_eq!(damage(&mut ui, &s, v, m, 440), None);
}

#[test]
fn keyframes_can_hold_reverse_and_replace_a_stop() {
    let curve = Keyframes::new(0.)
        .to(1., 0., Ease::Linear)
        .to(0.25, 3., Ease::Linear)
        .to(0.75, 4., Ease::Linear)
        .to(0.25, 4., Ease::Linear)
        .to(f32::NAN, 0., Ease::In);
    assert_eq!(curve.at(-10.), 0.);
    assert_eq!(curve.at(0.125), 2.);
    assert_eq!(curve.at(0.5), 4.);
    assert_eq!(curve.at(0.875), 2.);
    assert_eq!(curve.at(1.5), 0.);
}

#[cfg(feature = "art")]
#[test]
fn custom_frame_times_skip_missed_frames_without_drift_or_relayout() {
    let sprite = sprite(["A", "B", "C"])
        .durations([200, 50, 450])
        .playback(Playback::PingPong);
    let s = Session::page("anim", "帧序列", sprite).unwrap();
    let mut ui = Surface::default();
    for (ms, ch, delay) in [
        (0, "A", 200),
        (210, "B", 40),
        (250, "C", 450),
        (701, "B", 49),
        (750, "A", 200),
        (7750, "C", 450),
    ] {
        let scene = ui.render_at(&s, Metrics::touch(48, 24), FrameTime::at(ms));
        assert_eq!(scene.next_ms, Some(delay));
        assert_eq!(scene.layers[0].rect.w, 1);
        assert_eq!(scene.layers[0].ink[0].text, ch);
    }
}
