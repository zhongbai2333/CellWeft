//! Drive the actual egui host through its public entry point, without a service.
#![cfg(feature = "desktop")]

use cellweft_egui::{
    Desktop,
    egui::{Context, Event, Key, Modifiers, RawInput, Rect, pos2, vec2},
};

fn press(key: Key) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        })
        .into()
}

#[test]
fn desktop_search_reflow_cancel_restart_and_preview() {
    let ctx = Context::default();
    let mut app = Desktop::new(shelf_check::application(), None);
    let mut now = 0.;
    let mut frame = |app: &mut Desktop, width: f32, events| {
        now += 0.1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(width, 920.))),
            time: Some(now),
            events,
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| assert!(!app.show(ctx)));
        assert!(!out.shapes.is_empty());
    };
    frame(&mut app, 1080., vec![]);
    frame(&mut app, 1080., press(Key::Enter));
    frame(&mut app, 1080., vec![]);
    frame(&mut app, 1080., vec![Event::Paste("海".into())]);
    frame(&mut app, 1080., press(Key::Enter));
    assert_eq!(app.session().form().text("query"), Some("海"));
    assert_eq!(app.session().page_id(), "results");
    frame(&mut app, 1080., press(Key::ArrowDown));
    assert_eq!(app.session().form().focus_id(), Some("pick-71003"));
    frame(&mut app, 1080., press(Key::Enter));
    frame(&mut app, 390., vec![]);
    assert_eq!(app.session().form().focus_id(), Some("start-71003"));
    assert!(app.session().progress().is_none());
    frame(&mut app, 390., press(Key::Escape));
    assert_eq!(app.session().form().focus_id(), Some("pick-71003"));
    frame(&mut app, 390., press(Key::Enter));
    frame(&mut app, 390., press(Key::ArrowDown));
    frame(&mut app, 390., press(Key::Enter));
    assert!(app.session().form().visible("from-71003"));
    frame(&mut app, 390., press(Key::ArrowDown));
    frame(&mut app, 390., press(Key::ArrowRight));
    assert_eq!(app.session().form().number("from-71003"), Some(2));
    frame(&mut app, 390., press(Key::Escape));
    assert!(!app.session().form().visible("from-71003"));
    frame(&mut app, 390., press(Key::ArrowUp));
    frame(&mut app, 390., press(Key::Enter));
    let first = app.session().task_token().expect("first attempt");
    frame(&mut app, 390., press(Key::X));
    assert!(app.session().progress().is_none());
    assert_eq!(app.session().notice().text, "任务已取消");
    frame(&mut app, 1080., press(Key::Enter));
    assert!(!first.is_current(app.session()));
    assert!(app.session().pending("71003"));
    frame(&mut app, 1080., press(Key::Enter));
    assert_eq!(app.session().page_id(), "home");
    frame(&mut app, 1080., press(Key::J));
    assert_eq!(app.session().dialog().unwrap().title, "任务管理");
    for _ in 0..65 {
        frame(&mut app, 1080., vec![]);
    }
    let panel = &app.session().dialog().unwrap().body;
    assert_eq!(
        panel
            .matches("已完成 · 海上旧书店 · 第 2–64 章 · EPUB")
            .count(),
        1,
        "{panel}"
    );
    frame(&mut app, 1080., press(Key::Escape));
    assert_eq!(app.session().form().text("query"), Some("海"));
    assert_eq!(app.session().form().focus_id(), Some("query"));
    assert!(app.session().document().fields.is_empty());
}
