use super::*;
use egui::{Event, Id, PointerButton, RawInput, Rect, pos2, vec2};

#[test]
fn desktop_commands_produce_the_shared_reading_document() {
    let expected: cellweft_core::Document =
        serde_json::from_str(include_str!("../../../tests/reading.json")).unwrap();
    let mut app = Desktop::new(cellweft_catalog::settings(), None);
    app.send(Intent::on("indent", Action::Increase));
    app.send(Intent::on("bold", Action::Toggle));
    app.send(Intent::on("font", Action::Activate));
    app.send(Intent::Pick { index: 2 });
    app.send(Intent::on("size", Action::Increase));
    app.send(Intent::on("name", Action::Activate));
    app.edit.as_mut().unwrap().text = "银河，e\u{301}👩‍👩‍👧‍👦".into();
    app.submit();
    app.send(Intent::Save);
    assert_eq!(app.session().document(), expected);
    assert!(!app.session().dirty());
}

fn frame(app: &mut Desktop, ctx: &Context, width: f32, time: f64, events: Vec<Event>) {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(width, 920.))),
        time: Some(time),
        events,
        ..Default::default()
    };
    let output = ctx.run(raw, |ctx| {
        app.show(ctx);
    });
    assert!(!output.shapes.is_empty());
}

fn plus(ctx: &Context, name: &str) -> Rect {
    ctx.data_mut(|d| d.get_temp(Id::new(("adjust", name, "+"))))
        .expect("stepper placed")
}

fn key(k: Key, mods: Modifiers) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: mods,
    }
}

#[test]
fn egui_pointer_and_keyboard_use_the_same_history_across_reflow() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::studio(), None);
    for i in 0..3 {
        frame(&mut app, &ctx, 960., 0.03 * i as f64, vec![]);
    }
    let pos = plus(&ctx, "indent").center();
    assert!(plus(&ctx, "title_size").center().x > pos.x + 300.);
    for (n, pressed) in [true, false].into_iter().enumerate() {
        frame(
            &mut app,
            &ctx,
            960.,
            0.1 + n as f64 * 0.03,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    assert_eq!(app.session().document().fields["indent"], Value::Number(3));
    frame(&mut app, &ctx, 394., 0.2, vec![]);
    let small = plus(&ctx, "indent");
    let title = plus(&ctx, "title_size");
    assert!(small.bottom() < title.top() && title.right() <= 394.);
    frame(
        &mut app,
        &ctx,
        394.,
        0.3,
        vec![key(Key::Z, Modifiers::COMMAND)],
    );
    assert!(!app.session().dirty());
    frame(
        &mut app,
        &ctx,
        960.,
        0.4,
        vec![key(Key::Y, Modifiers::COMMAND)],
    );
    assert_eq!(app.session().document().fields["indent"], Value::Number(3));
    frame(
        &mut app,
        &ctx,
        960.,
        0.5,
        vec![key(Key::S, Modifiers::COMMAND)],
    );
    assert!(!app.session().dirty());
}

#[test]
fn drafts_shortcuts_and_quit_are_scoped_to_the_current_dialog() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::studio(), None);
    app.send(Intent::on("size", Action::Activate));
    app.edit.as_mut().unwrap().text = "99".into();
    app.submit();
    assert!(app.edit.as_ref().unwrap().error.is_some());
    assert_eq!(app.session().document().fields["size"], Value::Number(18));
    app.edit.as_mut().unwrap().text = "23".into();
    frame(
        &mut app,
        &ctx,
        800.,
        0.,
        vec![key(Key::S, Modifiers::COMMAND)],
    );
    assert_eq!(app.session().notice().serial, 1);
    app.submit();
    app.send(Intent::Quit);
    frame(
        &mut app,
        &ctx,
        800.,
        0.1,
        vec![key(Key::Z, Modifiers::COMMAND)],
    );
    assert_eq!(app.session().document().fields["size"], Value::Number(23));
    assert!(!app.exit);
    app.send(Intent::Pick { index: 0 });
    assert!(app.session().dialog().is_none() && app.session().dirty());
    app.send(Intent::Quit);
    app.send(Intent::Pick { index: 1 });
    assert!(app.exit);
}

#[test]
fn task_ticks_stop_on_cancel_and_after_completion() {
    let mut app = Desktop::new(cellweft_catalog::studio(), None);
    let ctx = Context::default();
    app.send(Intent::on("check", Action::Activate));
    frame(&mut app, &ctx, 820., 0., vec![]);
    frame(&mut app, &ctx, 820., 0.11, vec![]);
    assert!(app.session().progress().unwrap().percent > 0);
    app.send(Intent::CancelTask);
    frame(&mut app, &ctx, 820., 1., vec![]);
    assert!(app.scheduled.is_none());
    app.send(Intent::on("check", Action::Activate));
    for i in 0..21 {
        frame(&mut app, &ctx, 820., 1.2 + i as f64 * 0.1, vec![]);
    }
    assert!(app.scheduled.is_none());
    assert!(app.session().notice().text.contains("通过"));
}

#[test]
fn legacy_pages_and_all_palettes_render_at_minimum_size() {
    for name in ["profile", "settings", "studio"] {
        let ctx = Context::default();
        let mut app = Desktop::new(cellweft_catalog::application(name).unwrap(), None);
        for i in 0..4 {
            app.send(Intent::CycleTheme);
            frame(&mut app, &ctx, 380., f64::from(i), vec![]);
        }
        app.send(Intent::Palette);
        app.send(Intent::Filter {
            query: "name".into(),
        });
        frame(&mut app, &ctx, 380., 5., vec![]);
        app.send(Intent::Pick { index: 0 });
        assert_eq!(app.session().form().focus_id(), Some("name"));
    }
}

#[test]
fn palette_arrows_enter_filter_and_return_to_the_requested_control() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::studio(), None);
    let mut t = 0.;
    let mut draw = |app: &mut Desktop, events| {
        t += 0.05;
        frame(app, &ctx, 720., t, events);
    };
    draw(&mut app, vec![]);
    draw(&mut app, vec![key(Key::K, Modifiers::COMMAND)]);
    draw(&mut app, vec![]);
    draw(&mut app, vec![]);
    draw(&mut app, vec![key(Key::ArrowDown, Modifiers::NONE)]);
    assert_eq!(app.session().dialog().unwrap().index, 1);
    draw(&mut app, vec![key(Key::ArrowUp, Modifiers::NONE)]);
    assert_eq!(app.session().dialog().unwrap().index, 0);
    draw(&mut app, vec![Event::Text("name".into())]);
    assert_eq!(app.session().dialog().unwrap().query, "name");
    draw(&mut app, vec![key(Key::Enter, Modifiers::NONE)]);
    assert!(app.session().dialog().is_none());
    assert_eq!(app.session().form().focus_id(), Some("name"));
    draw(&mut app, vec![]);
    draw(&mut app, vec![key(Key::Enter, Modifiers::NONE)]);
    assert_eq!(app.edit.as_ref().unwrap().id, "name");
    draw(&mut app, vec![]);
    draw(&mut app, vec![Event::Text("潮汐".into())]);
    draw(&mut app, vec![key(Key::Enter, Modifiers::NONE)]);
    assert!(app.edit.is_none());
    assert_eq!(
        app.session().document().fields["name"],
        Value::Text("潮汐".into())
    );
}
