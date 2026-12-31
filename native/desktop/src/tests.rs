use super::*;
use cellweft_core::Value;
use egui::{Event, PointerButton, RawInput, Rect, pos2, vec2};

fn command(app: &mut Desktop, id: &str, text: Option<&str>) -> Effect {
    let v = app.host.render(Metrics::pointer(108, 32), 0).version;
    let mut next = cellweft_core::grid::Event::new(v, id);
    next.text = text.map(str::to_owned);
    let result = app.host.event(next);
    app.exit = result == Effect::Exit;
    result
}
#[test]
fn desktop_commands_produce_the_shared_reading_document() {
    let expected: cellweft_core::Document =
        serde_json::from_str(include_str!("../../../tests/reading.json")).unwrap();
    let mut app = Desktop::new(cellweft_catalog::settings(), None);
    for id in [
        "inc:indent",
        "field:bold",
        "field:font",
        "pick:2",
        "inc:size",
        "field:name",
    ] {
        assert_ne!(command(&mut app, id, None), Effect::Rejected);
    }
    command(&mut app, "commit", Some("银河，e\u{301}👩‍👩‍👧‍👦"));
    command(&mut app, "save", None);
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

fn plus(app: &Desktop, name: &str) -> Rect {
    app.input.boxes[&format!("inc:{name}")]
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

fn key_up(k: Key, mods: Modifiers) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: mods,
    }
}

#[test]
fn arrow_keys_use_the_live_grid_including_batched_keys_and_reflow() {
    use cellweft_core::{Field, Session, layout::grid};
    let ctx = Context::default();
    let session = Session::page(
        "a",
        "位置",
        grid(
            2,
            30,
            [
                Field::button("a", "一"),
                Field::button("b", "二"),
                Field::button("c", "三"),
                Field::button("d", "四"),
            ],
        ),
    )
    .unwrap()
    .spatial_navigation();
    let mut app = Desktop::new(session, None);
    frame(&mut app, &ctx, 1120., 0., vec![]);
    frame(
        &mut app,
        &ctx,
        1120.,
        0.1,
        vec![
            key(Key::ArrowRight, Modifiers::NONE),
            key(Key::ArrowDown, Modifiers::NONE),
        ],
    );
    assert_eq!(app.session().form().focus_id(), Some("d"));
    frame(&mut app, &ctx, 360., 0.2, vec![]);
    frame(
        &mut app,
        &ctx,
        360.,
        0.3,
        vec![key(Key::ArrowLeft, Modifiers::NONE)],
    );
    assert_eq!(app.session().form().focus_id(), Some("d"));
    frame(
        &mut app,
        &ctx,
        360.,
        0.4,
        vec![key(Key::ArrowUp, Modifiers::NONE)],
    );
    assert_eq!(app.session().form().focus_id(), Some("c"));
}

#[test]
fn commands_batched_by_the_window_run_in_arrival_order_until_scope_changes() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::studio(), None);
    frame(&mut app, &ctx, 960., 0., vec![]);
    frame(
        &mut app,
        &ctx,
        960.,
        0.1,
        vec![
            key(Key::ArrowDown, Modifiers::NONE),
            key(Key::ArrowRight, Modifiers::NONE),
            key(Key::ArrowRight, Modifiers::NONE),
            key(Key::S, Modifiers::COMMAND),
        ],
    );
    assert_eq!(app.session().document().fields["indent"], Value::Number(4));
    assert_eq!(app.session().document().fields["size"], Value::Number(18));
    assert!(!app.session().dirty());
    frame(
        &mut app,
        &ctx,
        960.,
        0.2,
        vec![
            key(Key::K, Modifiers::COMMAND),
            key(Key::ArrowLeft, Modifiers::NONE),
            key(Key::ArrowDown, Modifiers::NONE),
        ],
    );
    assert_eq!(app.session().dialog().unwrap().index, 0);
    assert_eq!(app.session().document().fields["indent"], Value::Number(4));
}

#[test]
fn palette_filters_before_enter_and_ime_commit_does_not_accept() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::studio(), None);
    command(&mut app, "key:find", None);
    frame(&mut app, &ctx, 720., 0., vec![]);
    frame(&mut app, &ctx, 720., 0.1, vec![]);
    frame(
        &mut app,
        &ctx,
        720.,
        0.2,
        vec![Event::Text("name".into()), key(Key::Enter, Modifiers::NONE)],
    );
    assert_eq!(app.session().form().focus_id(), Some("name"));
    assert!(app.session().dialog().is_none());
    command(&mut app, "field:name", None);
    frame(&mut app, &ctx, 720., 0.3, vec![]);
    frame(
        &mut app,
        &ctx,
        720.,
        0.4,
        vec![
            Event::Ime(egui::ImeEvent::Enabled),
            Event::Ime(egui::ImeEvent::Preedit("chao".into())),
        ],
    );
    frame(
        &mut app,
        &ctx,
        720.,
        0.5,
        vec![
            Event::Ime(egui::ImeEvent::Commit("潮".into())),
            key(Key::Enter, Modifiers::NONE),
        ],
    );
    assert_eq!(app.host.render(Metrics::pointer(80, 30), 0).scope, "edit");
    assert_eq!(app.input.draft, "潮");
    frame(
        &mut app,
        &ctx,
        720.,
        0.6,
        vec![key(Key::Enter, Modifiers::NONE)],
    );
    assert_eq!(
        app.session().document().fields["name"],
        Value::Text("潮".into())
    );
}

#[test]
fn egui_pointer_and_keyboard_use_the_same_history_across_reflow() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::studio(), None);
    for i in 0..3 {
        frame(&mut app, &ctx, 960., 0.03 * i as f64, vec![]);
    }
    let pos = plus(&app, "indent").center();
    assert!(plus(&app, "title_size").center().x > pos.x + 300.);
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
    let small = plus(&app, "indent");
    let title = plus(&app, "title_size");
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
    assert_eq!(command(&mut app, "field:size", None), Effect::Edit);
    assert_eq!(command(&mut app, "commit", Some("34")), Effect::Rejected);
    assert_eq!(app.session().document().fields["size"], Value::Number(18));
    assert_eq!(command(&mut app, "commit", Some("23")), Effect::Updated);
    command(&mut app, "key:quit", None);
    frame(
        &mut app,
        &ctx,
        800.,
        0.1,
        vec![key(Key::Z, Modifiers::COMMAND)],
    );
    assert_eq!(app.session().document().fields["size"], Value::Number(23));
    assert!(!app.exit);
    command(&mut app, "pick:0", None);
    assert!(app.session().dialog().is_none() && app.session().dirty());
    command(&mut app, "key:quit", None);
    command(&mut app, "pick:1", None);
    assert!(app.exit);
}

#[test]
fn task_ticks_stop_on_cancel_and_after_completion() {
    let mut app = Desktop::new(cellweft_catalog::studio(), None);
    let ctx = Context::default();
    command(&mut app, "field:check", None);
    frame(&mut app, &ctx, 820., 0., vec![]);
    frame(&mut app, &ctx, 820., 0.11, vec![]);
    assert!(app.session().progress().unwrap().percent > 0);
    command(&mut app, "stop", None);
    frame(&mut app, &ctx, 820., 1., vec![]);
    assert!(app.scheduled.is_none());
    command(&mut app, "field:check", None);
    for i in 0..21 {
        frame(&mut app, &ctx, 820., 1.2 + i as f64 * 0.1, vec![]);
    }
    assert!(app.scheduled.is_none());
    assert!(app.session().notice().text.contains("通过"));
}

#[test]
fn x_cancels_only_from_the_main_page_outside_text_entry() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::studio(), None);
    command(&mut app, "field:check", None);
    command(&mut app, "field:name", None);
    frame(&mut app, &ctx, 820., 0., vec![]);
    frame(
        &mut app,
        &ctx,
        820.,
        0.1,
        vec![key(Key::X, Modifiers::NONE), Event::Text("x".into())],
    );
    assert!(app.input.draft.contains('x'));
    assert!(app.session().progress().is_some());
    frame(
        &mut app,
        &ctx,
        820.,
        0.2,
        vec![key(Key::Escape, Modifiers::NONE)],
    );
    // A held letter crossing out of an editor is not a fresh shortcut.
    // egui derives repeat from the key-down set, even across frames.
    frame(
        &mut app,
        &ctx,
        820.,
        0.25,
        vec![
            key(Key::X, Modifiers::NONE),
            key_up(Key::X, Modifiers::NONE),
        ],
    );
    assert!(app.session().progress().is_some());
    frame(
        &mut app,
        &ctx,
        820.,
        0.3,
        vec![
            key(Key::X, Modifiers::COMMAND),
            key_up(Key::X, Modifiers::COMMAND),
        ],
    );
    assert!(app.session().progress().is_some());
    frame(
        &mut app,
        &ctx,
        820.,
        0.4,
        vec![key(Key::X, Modifiers::NONE)],
    );
    assert!(app.session().progress().is_none());
    assert_eq!(app.session().notice().text, "任务已取消");
}

#[test]
fn legacy_pages_and_all_palettes_render_at_minimum_size() {
    for name in ["profile", "settings", "studio"] {
        let ctx = Context::default();
        let mut app = Desktop::new(cellweft_catalog::application(name).unwrap(), None);
        for i in 0..4 {
            command(&mut app, "key:theme", None);
            frame(&mut app, &ctx, 380., f64::from(i), vec![]);
        }
        command(&mut app, "key:find", None);
        command(&mut app, "search", Some("name"));
        frame(&mut app, &ctx, 380., 5., vec![]);
        command(&mut app, "pick:0", None);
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
    assert_eq!(app.host.render(Metrics::pointer(80, 30), 0).scope, "edit");
    draw(&mut app, vec![]);
    draw(&mut app, vec![Event::Text("潮汐".into())]);
    draw(&mut app, vec![key(Key::Enter, Modifiers::NONE)]);
    assert_eq!(app.host.render(Metrics::pointer(80, 30), 0).scope, "main");
    assert_eq!(
        app.session().document().fields["name"],
        Value::Text("潮汐".into())
    );
}

#[test]
fn accesskit_describes_controls_and_hides_modal_background() {
    use egui::accesskit::Role;
    let ctx = Context::default();
    ctx.enable_accesskit();
    let mut app = Desktop::new(cellweft_catalog::studio(), None).with_touch(true);
    let tree = |app: &mut Desktop| {
        let output = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(400., 820.))),
                ..Default::default()
            },
            |ctx| {
                app.show(ctx);
            },
        );
        output.platform_output.accesskit_update.unwrap().nodes
    };
    let nodes = tree(&mut app);
    assert!(nodes.iter().any(|(_, n)| n.role() == Role::Switch
        && n.label() == Some("标题加粗")
        && n.toggled().is_some()));
    assert!(
        nodes
            .iter()
            .any(|(_, n)| n.role() == Role::Button && n.label() == Some("增加首行缩进"))
    );
    let plus = plus(&app, "indent");
    assert!(plus.width() >= 48. && plus.height() >= 48.);
    command(&mut app, "key:find", None);
    let nodes = tree(&mut app);
    assert!(nodes.iter().all(|(_, n)| n.role() != Role::Switch));
    assert!(
        nodes
            .iter()
            .any(|(_, n)| n.label() == Some("查找设置与命令"))
    );
}

#[test]
fn resize_between_press_and_release_does_not_edit() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::studio(), None);
    frame(&mut app, &ctx, 940., 0., vec![]);
    let pos = plus(&app, "indent").center();
    for (i, pressed) in [true, false].into_iter().enumerate() {
        frame(
            &mut app,
            &ctx,
            if pressed { 940. } else { 390. },
            (i + 1) as f64 * 0.03,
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
    assert!(!app.session().dirty());
}

#[test]
fn short_touch_windows_keep_status_and_dialog_exit_hittable() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::studio(), None).with_touch(true);
    let show = |app: &mut Desktop| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(390., 410.))),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            app.show(ctx);
        });
    };
    show(&mut app);
    let status = app.input.boxes["status"];
    assert!(status.bottom() <= 410. && status.top() > 300.);
    command(&mut app, "find", None);
    show(&mut app);
    let back = app.input.boxes["back"];
    assert!(back.bottom() <= 410. && back.height() >= 48.);
    assert!(!app.input.boxes.contains_key("save"));
}

#[test]
fn range_allows_horizontal_drag_but_not_scroll_or_vertical_detour() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::studio(), None).with_touch(true);
    let mut t = 0.;
    let mut draw = |app: &mut Desktop, events| {
        t += 0.03;
        frame(app, &ctx, 825., t, events);
    };
    draw(&mut app, vec![]);
    let track = app.input.boxes["range:size"];
    let start = track.center();
    let end = pos2(track.right() - 3., start.y);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for detour in [
        Some(Event::PointerMoved(start + vec2(1., 60.))),
        Some(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., 24.),
            modifiers: Modifiers::NONE,
        }),
        None,
    ] {
        draw(
            &mut app,
            vec![Event::PointerMoved(start), button(start, true)],
        );
        let cancelled = detour.is_some();
        if let Some(e) = detour {
            draw(&mut app, vec![e]);
        }
        draw(&mut app, vec![Event::PointerMoved(end)]);
        draw(&mut app, vec![button(end, false)]);
        let expected = if cancelled { 18 } else { 32 };
        assert_eq!(
            app.session().document().fields["size"],
            Value::Number(expected)
        );
    }
    command(&mut app, "undo", None);
    assert_eq!(app.session().document().fields["size"], Value::Number(18));
}

#[test]
fn short_click_with_down_and_up_in_one_frame_is_not_lost() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::studio(), None);
    frame(&mut app, &ctx, 1080., 0., vec![]);
    let pos = plus(&app, "indent").center();
    let event = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        &mut app,
        &ctx,
        1080.,
        0.1,
        vec![Event::PointerMoved(pos), event(true), event(false)],
    );
    assert_eq!(app.session().document().fields["indent"], Value::Number(3));
    // A compositor may also deliver the following shortcut with a click.
    frame(
        &mut app,
        &ctx,
        1080.,
        0.2,
        vec![event(true), event(false), key(Key::S, Modifiers::COMMAND)],
    );
    assert_eq!(app.session().document().fields["indent"], Value::Number(4));
    assert!(!app.session().dirty());
}

#[test]
fn workspace_tracks_window_resizing_and_navigation_in_real_egui_frames() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::studio(), None);
    let mut time = 0.;
    let mut draw = |app: &mut Desktop, width, events| {
        time += 0.04;
        frame(app, &ctx, width, time, events);
    };
    for w in [1440., 1920., 2560., 3440.] {
        draw(&mut app, w, vec![]);
        draw(&mut app, w, vec![]);
        let boxes = &app.input.boxes;
        assert!(boxes["preview:open"].right() > w - 90.);
        assert!(boxes["nav:size"].right() < boxes["field:size"].left());
        assert!(boxes["field:title_size"].right() < boxes["preview:body"].left());
        assert_eq!(boxes["field:size"].top(), boxes["field:title_size"].top());
    }
    let pos = app.input.boxes["nav:name"].center();
    for pressed in [true, false] {
        draw(
            &mut app,
            3440.,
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
    assert_eq!(app.session().form().focus_id(), Some("name"));
    draw(&mut app, 390., vec![]);
    assert!(!app.input.boxes.contains_key("preview:open"));
    assert!(app.input.boxes.contains_key("preview"));
    assert_eq!(app.session().form().focus_id(), Some("name"));
}

#[test]
fn author_text_scale_recomputes_desktop_touch_targets() {
    use cellweft_core::Style;
    let ctx = Context::default();
    for scale in [75, 100, 125, 150, 175, 200] {
        let ui = cellweft_catalog::studio().style(Style::default().text_scale(scale));
        let mut app = Desktop::new(ui, None).with_touch(true);
        frame(&mut app, &ctx, 1450., 0., vec![]);
        for id in [
            "save",
            "inc:size",
            "dec:size",
            "field:size",
            "field:name",
            "field:bold",
        ] {
            let b = app.input.boxes[id];
            assert!(b.width() >= 48. && b.height() >= 48., "{scale} {id} {b:?}");
            assert!(b.left() >= 0. && b.right() <= 1450.);
        }
        assert_eq!(app.input.boxes.contains_key("nav:name"), scale <= 100);
    }
}

#[test]
fn gallery_touch_survives_animation_ticks_and_resizes_before_editing() {
    let ctx = Context::default();
    ctx.enable_accesskit();
    let mut app = Desktop::new(cellweft_catalog::gallery(), None).with_touch(true);
    let draw = |app: &mut Desktop, width, time, events| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(width, 960.))),
            time: Some(time),
            events,
            ..Default::default()
        };
        ctx.run(raw, |ctx| {
            app.show(ctx);
        })
        .platform_output
        .accesskit_update
        .unwrap()
    };
    let first = draw(&mut app, 480., 0., vec![]);
    let target = app.input.boxes["field:sweep"];
    assert!(target.width() >= 48. && target.height() >= 48.);
    let pos = target.center();
    let press = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let second = draw(
        &mut app,
        480.,
        0.1,
        vec![Event::PointerMoved(pos), press(true)],
    );
    let third = draw(&mut app, 480., 0.5, vec![]);
    assert_eq!(second.focus, third.focus);
    assert!(
        first
            .nodes
            .iter()
            .any(|(_, n)| n.label() == Some("视图，站点"))
    );
    draw(&mut app, 480., 0.6, vec![press(false)]);
    assert_eq!(app.session().form().flag("sweep"), Some(false));
    draw(&mut app, 1536., 0.7, vec![key(Key::Z, Modifiers::COMMAND)]);
    assert_eq!(app.session().form().flag("sweep"), Some(true));
    assert!(!app.session().dirty());
}

#[test]
fn gallery_tab_navigation_and_multiline_enter_preserve_newlines_and_history() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::gallery(), None);
    frame(&mut app, &ctx, 960., 0., vec![]);
    let right = || key(Key::ArrowRight, Modifiers::NONE);
    frame(&mut app, &ctx, 960., 0.1, vec![right(), right()]);
    assert_eq!(app.session().form().text("view"), Some("log"));
    assert!(!app.session().dirty());
    let initial = app.session().form().text("notes").unwrap().to_owned();
    assert_ne!(command(&mut app, "field:notes", None), Effect::Rejected);
    frame(&mut app, &ctx, 720., 0.2, vec![]);
    frame(&mut app, &ctx, 720., 0.3, vec![]);
    frame(
        &mut app,
        &ctx,
        720.,
        0.4,
        vec![
            Event::Text("海风".into()),
            key(Key::Enter, Modifiers::NONE),
            Event::Text("  灯塔".into()),
        ],
    );
    assert_eq!(app.session().form().text("notes"), Some(initial.as_str()));
    assert_eq!(app.input.draft, "海风\n  灯塔");
    frame(
        &mut app,
        &ctx,
        1280.,
        0.5,
        vec![key(Key::Enter, Modifiers::COMMAND)],
    );
    assert!(app.session().dirty());
    assert_eq!(app.session().form().text("notes"), Some("海风\n  灯塔"));
    frame(
        &mut app,
        &ctx,
        1280.,
        0.6,
        vec![key(Key::Z, Modifiers::COMMAND)],
    );
    assert_eq!(app.session().form().text("notes"), Some(initial.as_str()));
    assert!(!app.session().dirty());
}

#[test]
fn keyboard_can_toggle_a_painted_control_then_navigate_back_to_tabs() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::gallery(), None);
    let mut time = 0.;
    let mut send = |app: &mut Desktop, events| {
        frame(app, &ctx, 1080., time, events);
        time += 0.15;
        frame(app, &ctx, 1080., time, vec![]);
        time += 0.15;
    };
    send(&mut app, vec![]);
    send(&mut app, vec![key(Key::ArrowDown, Modifiers::NONE)]);
    assert_eq!(app.session().form().focus_id(), Some("sweep"));
    send(&mut app, vec![key(Key::Enter, Modifiers::NONE)]);
    assert_eq!(app.session().form().flag("sweep"), Some(false));
    send(&mut app, vec![key(Key::S, Modifiers::COMMAND)]);
    assert!(!app.session().dirty());
    send(&mut app, vec![key(Key::ArrowUp, Modifiers::NONE)]);
    send(&mut app, vec![key(Key::ArrowRight, Modifiers::NONE)]);
    assert_eq!(app.session().form().text("view"), Some("stations"));
    assert!(!app.session().dirty());
}

#[test]
fn host_motion_preference_freezes_ink_without_changing_the_document() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::gallery(), None);
    let doc = app.session().document();
    app.set_reduced_motion(true);
    frame(&mut app, &ctx, 1080., 0., vec![]);
    assert_eq!(ctx.style().animation_time, 0.);
    let metrics = paint::GridUnit::new(100, false)
        .metrics(Rect::from_min_size(pos2(0., 0.), vec2(1080., 920.)), false);
    let time = cellweft_core::grid::FrameTime::at(0).reduced(true);
    assert_eq!(app.host.render_at(metrics, time).next_ms, None);
    app.set_reduced_motion(false);
    frame(&mut app, &ctx, 1080., 0.1, vec![]);
    assert!(ctx.style().animation_time > 0.);
    assert!(
        app.host
            .render_at(metrics, cellweft_core::grid::FrameTime::at(100))
            .next_ms
            .is_some()
    );
    assert_eq!(app.session().document(), doc);
    assert!(!app.session().dirty());
}

#[test]
fn tab_leaves_the_view_group_and_shift_tab_returns_to_the_active_view() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::gallery(), None);
    let mut time = 0.;
    let mut send = |app: &mut Desktop, events| {
        frame(app, &ctx, 1080., time, events);
        time += 0.1;
        frame(app, &ctx, 1080., time, vec![]);
        time += 0.1;
    };
    send(&mut app, vec![]);
    send(&mut app, vec![key(Key::ArrowDown, Modifiers::NONE)]);
    send(&mut app, vec![key(Key::ArrowUp, Modifiers::NONE)]);
    let home = egui::Id::new(("cw", "main", "widget:view:home"));
    assert!(ctx.memory(|m| m.has_focus(home)));
    send(&mut app, vec![key(Key::Tab, Modifiers::NONE)]);
    assert_eq!(app.session().form().focus_id(), Some("sweep"));
    send(&mut app, vec![key(Key::Tab, Modifiers::SHIFT)]);
    assert_eq!(app.session().form().focus_id(), Some("view"));
    assert!(ctx.memory(|m| m.has_focus(home)));
    send(&mut app, vec![key(Key::ArrowRight, Modifiers::NONE)]);
    assert_eq!(app.session().form().text("view"), Some("stations"));
    assert!(!app.session().dirty());
}

#[test]
fn accesskit_exposes_nested_headings_without_focusing_them() {
    use egui::accesskit::Role;
    let ctx = Context::default();
    ctx.enable_accesskit();
    let mut app = Desktop::new(cellweft_catalog::monitor(), None);
    for (w, h) in [(1280., 900.), (398., 844.)] {
        let output = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(w, h))),
                ..Default::default()
            },
            |ctx| {
                app.show(ctx);
            },
        );
        let update = output.platform_output.accesskit_update.unwrap();
        for (title, level) in [
            ("值守概览", 1),
            ("调节灯光", 2),
            ("信号设置", 3),
            ("潮位曲线", 2),
        ] {
            let (id, node) = update
                .nodes
                .iter()
                .find(|(_, node)| node.role() == Role::Heading && node.label() == Some(title))
                .unwrap();
            assert_eq!(node.level(), Some(level));
            assert_ne!(update.focus, *id);
        }
    }
}

#[test]
fn slow_release_activates_once_without_a_click_deadline() {
    for touch in [false, true] {
        let ctx = Context::default();
        let mut app = Desktop::new(cellweft_catalog::gallery(), None).with_touch(touch);
        frame(&mut app, &ctx, 1080., 0., vec![]);
        let pos = app.input.boxes["field:sweep"].center();
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let finger = |phase| Event::Touch {
            device_id: egui::TouchDeviceId(0),
            id: egui::TouchId(1),
            phase,
            pos,
            force: None,
        };
        let mut start = vec![Event::PointerMoved(pos), button(true)];
        let mut end = vec![button(false)];
        if touch {
            start.insert(0, finger(egui::TouchPhase::Start));
            end.insert(0, finger(egui::TouchPhase::End));
            end.push(Event::PointerGone);
        }
        frame(&mut app, &ctx, 1080., 0.1, start);
        frame(&mut app, &ctx, 1080., 1.2, vec![]);
        assert_eq!(app.session().form().flag("sweep"), Some(true));
        frame(&mut app, &ctx, 1080., 3.5, end);
        frame(&mut app, &ctx, 1080., 4.0, vec![]);
        assert_eq!(app.session().form().flag("sweep"), Some(false));
        frame(
            &mut app,
            &ctx,
            1080.,
            4.1,
            vec![key(Key::Z, Modifiers::COMMAND)],
        );
        assert_eq!(app.session().form().flag("sweep"), Some(true));
    }
}

#[test]
fn slow_release_never_reactivates_a_cancelled_press() {
    for cancel in ["leave", "scroll", "blur", "resize", "edge", "touch", "gone"] {
        let ctx = Context::default();
        let mut app = Desktop::new(cellweft_catalog::studio(), None);
        frame(&mut app, &ctx, 1080., 0., vec![]);
        let target = plus(&app, "indent");
        let pos = target.left_center() + vec2(2., 0.);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(
            &mut app,
            &ctx,
            1080.,
            0.1,
            vec![Event::PointerMoved(pos), button(true)],
        );
        let events = match cancel {
            "scroll" => vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., -12.),
                modifiers: Modifiers::NONE,
            }],
            "gone" => vec![Event::PointerGone],
            "touch" => vec![Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(1),
                phase: egui::TouchPhase::Cancel,
                pos,
                force: None,
            }],
            "blur" => vec![Event::WindowFocused(false)],
            "leave" => vec![Event::PointerMoved(pos - vec2(32., 0.))],
            "edge" => vec![Event::PointerMoved(pos - vec2(4., 0.))],
            _ => vec![],
        };
        frame(
            &mut app,
            &ctx,
            if cancel == "resize" { 390. } else { 1080. },
            1.2,
            events,
        );
        frame(
            &mut app,
            &ctx,
            1080.,
            2.7,
            vec![Event::PointerMoved(pos), button(false)],
        );
        assert!(!app.session().dirty(), "{cancel}");
    }
}

// Measure visible meshes in a real page after egui's physical pixel snap.
// CI without a CJK font exercises the zero-offset path in paint's unit tests.
#[test]
fn mixed_scripts_share_a_visual_center_at_multiple_densities() {
    let ctx = Context::default();
    let Some(path) = install_system_font(&ctx) else {
        return;
    };
    let mut app = Desktop::new(cellweft_catalog::monitor(), None);
    let scene = app.host.render(Metrics::pointer(120, 32), 0);
    for (density, percent) in [1., 1.25, 2.]
        .into_iter()
        .flat_map(|d| [75, 100, 125, 150, 200].map(|p| (d, p)))
    {
        let unit = paint::GridUnit::new(percent, false);
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(
                pos2(0., 0.),
                vec2(120. * unit.cell, 33. * unit.line),
            )),
            ..Default::default()
        };
        raw.viewports
            .get_mut(&raw.viewport_id)
            .unwrap()
            .native_pixels_per_point = Some(density);
        let out = ctx.run(raw, |ctx| {
            paint::draw(ctx, scene, &mut app.input, unit);
        });
        let center = |needle: &str| {
            out.shapes
                .iter()
                .find_map(|s| {
                    let egui::Shape::Text(t) = &s.shape else {
                        return None;
                    };
                    if !t.galley.text().contains(needle) {
                        return None;
                    }
                    let mut bounds = Rect::NOTHING;
                    for glyph in &t.galley.rows[0].glyphs {
                        if needle.contains(glyph.chr) {
                            bounds = bounds.union(Rect::from_min_size(
                                glyph.pos + glyph.uv_rect.offset,
                                glyph.uv_rect.size,
                            ));
                        }
                    }
                    Some((t.pos.y * density).round() / density + bounds.center().y)
                })
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        for (han, latin) in [("值", "TIDELINE"), ("照", "1064")] {
            let dy = center(han) - center(latin);
            assert!(
                dy.abs() <= 1.25,
                "{path:?} at {density}x/{percent}%: {han} vs {latin} = {dy} pt"
            );
        }
    }
}

#[test]
fn held_or_batched_cancel_never_targets_an_unseen_successor() {
    let ctx = Context::default();
    let mut s = cellweft_catalog::settings();
    let plan = || cellweft_core::Background::new("work", || cellweft_core::Update::Progress(0));
    s.enqueue(plan()).unwrap();
    let next = s.enqueue(plan()).unwrap();
    let mut app = Desktop::new(s, None);
    let cancel = || key(Key::X, Modifiers::NONE);
    frame(&mut app, &ctx, 820., 0., vec![]);
    frame(&mut app, &ctx, 820., 0.02, vec![cancel(), cancel()]);
    assert!(next.is_current(app.session()));
    frame(&mut app, &ctx, 820., 0.04, vec![cancel()]);
    assert!(next.is_current(app.session()));
    frame(
        &mut app,
        &ctx,
        820.,
        0.06,
        vec![key_up(Key::X, Modifiers::NONE), cancel()],
    );
    assert!(app.session().progress().is_none());
}

#[test]
fn modal_replaces_background_and_a_flash_adds_only_a_live_status() {
    use cellweft_core::{Field, Popup, Response, Toast};
    use egui::accesskit::{Live, Role};
    let ctx = Context::default();
    ctx.enable_accesskit();
    let mut session = Session::new("layers", "本地", vec![Field::button("show", "打开文件")])
        .unwrap()
        .on_button(|id, _| {
            if id == "show" {
                Response::Popup(Popup::new("文件操作").command("应用", "apply"))
            } else {
                Response::Toast(Toast::success("已保存").duration(500))
            }
        });
    session.notify("仍需处理的错误", true);
    let mut app = Desktop::new(session, None).with_touch(true);
    app.set_reduced_motion(true);
    let tree = |app: &mut Desktop, time: f64| {
        ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(390., 820.))),
                time: Some(time),
                ..Default::default()
            },
            |ctx| {
                app.show(ctx);
            },
        )
        .platform_output
        .accesskit_update
        .unwrap()
        .nodes
    };
    let _ = tree(&mut app, 0.);
    command(&mut app, "field:show", None);
    let modal = tree(&mut app, 0.10);
    assert!(modal.iter().all(|(_, n)| n.label() != Some("打开文件")));
    assert!(modal.iter().any(|(_, n)| n.label() == Some("应用")));
    assert!(app.input.boxes["pick:0"].height() >= 48.);
    command(&mut app, "pick:0", None);
    let active = tree(&mut app, 0.20);
    assert_eq!(
        active
            .iter()
            .filter(|(_, n)| n.label() == Some("已保存")
                && n.role() == Role::Status
                && n.live() == Some(Live::Polite))
            .count(),
        1
    );
    assert!(active.iter().any(|(_, n)| n.label() == Some("打开文件")));
    assert!(
        active
            .iter()
            .any(|(_, n)| n.label() == Some("仍需处理的错误")
                && n.role() == Role::Alert
                && n.live() == Some(Live::Assertive))
    );
    assert!(
        tree(&mut app, 0.71)
            .iter()
            .all(|(_, n)| n.label() != Some("已保存"))
    );
}

#[test]
fn page_fade_guards_new_buttons_but_escape_can_reverse_immediately() {
    let ctx = Context::default();
    let mut app = Desktop::new(cellweft_catalog::flow(), None);
    frame(&mut app, &ctx, 900., 0., vec![]);
    app.host.send(cellweft_core::Intent::push("report"));
    frame(&mut app, &ctx, 900., 0.050, vec![]);
    let button = app.input.boxes["field:advanced"].center();
    for (time, pressed) in [(0.08, true), (0.10, false)] {
        frame(
            &mut app,
            &ctx,
            900.,
            time,
            vec![
                Event::PointerMoved(button),
                Event::PointerButton {
                    pos: button,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    assert!(!app.session().form().visible("hours"));
    frame(
        &mut app,
        &ctx,
        900.,
        0.125,
        vec![key(Key::Escape, Modifiers::NONE)],
    );
    assert_eq!(app.session().page_id(), "dock");
    frame(&mut app, &ctx, 900., 0.13, vec![]);
    frame(&mut app, &ctx, 900., 0.31, vec![]);
    assert!(app.input.boxes.contains_key("field:open"));
    app.set_reduced_motion(true);
    app.host.send(cellweft_core::Intent::push("report"));
    frame(&mut app, &ctx, 900., 0.35, vec![]);
    assert!(app.input.boxes.contains_key("field:advanced"));
}
