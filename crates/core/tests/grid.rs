mod common;
use cellweft_core::{
    Action, Intent, Reject, Signal,
    grid::{Event, Metrics, Scene, Surface},
    prelude::*,
};
use common::geometry;
fn sample() -> Session {
    Session::page(
        "sample",
        "排版",
        stack([
            columns([
                section(
                    "正文",
                    [
                        Field::slider("size", "字号", 18, 12, 30, "px")
                            .help("每行显示的字数由字号决定。"),
                        Field::stepper("indent", "首行缩进", 2, 0, 4, "em"),
                    ],
                ),
                section(
                    "标题",
                    [
                        Field::segmented(
                            "alignment",
                            "对齐",
                            "c",
                            [("l", "左"), ("c", "中"), ("r", "右")],
                        ),
                        Field::switch("bold", "加粗", true),
                    ],
                ),
            ]),
            section(
                "其他",
                [
                    Field::text("name", "方案名称", "🌊 海边 👩‍👩‍👧‍👦 e\u{301}", 40),
                    Field::button("check", "检查版式"),
                ],
            ),
        ]),
    )
    .unwrap()
    .panel("预览", |_| "　　段落\n\n第二段。".repeat(20))
}

#[test]
fn layouts_keep_disjoint_measured_targets_and_whole_graphemes() {
    let mut app = sample();
    let mut ui = Surface::default();
    for &(min_w, min_h) in &[(1, 1), (6, 2), (5, 2), (3, 1), (4, 2), (8, 3)] {
        for cols in (min_w * 2).max(12)..=122 {
            let m = Metrics {
                cols,
                rows: 31,
                min_w,
                min_h,
            };
            let doc = ui.render(&app, m, 0);
            geometry(doc, m);
            let a = doc.region("field:size").unwrap();
            let b = doc
                .region("field:alignment")
                .or_else(|| doc.region("option:alignment:0"))
                .unwrap();
            assert_eq!(
                a.rect.x < b.rect.x && a.rect.y == b.rect.y,
                cols >= 76,
                "width {cols}, {min_w}x{min_h}"
            );
            if cols >= 76 {
                assert!(doc.ink.iter().any(|g| g.text == "👩‍👩‍👧‍👦" && g.rect.w == 2));
                assert!(doc.ink.iter().any(|g| g.text == "e\u{301}"));
            }
        }
    }
    for op in [
        Intent::Help,
        Intent::Palette,
        Intent::Panel,
        Intent::Select {
            id: "alignment".into(),
        },
    ] {
        app.send(op).unwrap();
        for cols in [12, 16, 24, 40, 80, 118] {
            let m = Metrics::touch(cols, 11);
            let doc = ui.render(&app, m, 0);
            geometry(doc, m);
            assert!(doc.region("save").is_none());
            assert!(doc.region("back").is_some());
        }
        app.send(Intent::Back).unwrap();
    }
}

#[test]
fn stale_coordinates_never_dispatch_after_resize_or_modal_change() {
    let mut app = sample();
    let mut ui = Surface::default();
    let m = Metrics::touch(40, 30);
    let doc = ui.render(&app, m, 0);
    let plus = doc.region("inc:indent").unwrap();
    assert_eq!((plus.rect.w, plus.rect.h), (6, 2));
    let v = doc.version;
    assert_eq!(v, ui.render(&app, m, 1).version);
    let newer = ui.render(&app, Metrics::touch(80, 18), 1).version;
    assert_eq!(
        ui.dispatch(&mut app, Event::new(v, "inc:indent")),
        Err(Reject::Stale)
    );
    ui.dispatch(&mut app, Event::new(newer, "inc:indent"))
        .unwrap();
    assert_eq!(app.form().values()["indent"], Value::Number(3));
    assert_eq!(
        ui.dispatch(&mut app, Event::new(newer, "inc:indent")),
        Err(Reject::Stale)
    );
    app.send(Intent::Discard).unwrap();
    let doc = ui.render(&app, m, 0);
    geometry(doc, m);
    let v = doc.version;
    assert_eq!(
        ui.dispatch(&mut app, Event::new(v, "inc:indent")),
        Err(Reject::Stale)
    );
    ui.dispatch(&mut app, Event::new(v, "back")).unwrap();
    assert_eq!(app.form().values()["indent"], Value::Number(3));
}

#[test]
fn editor_keeps_invalid_draft_out_of_model_and_cancels_independently() {
    let mut app = sample();
    let mut ui = Surface::default();
    let m = Metrics::touch(16, 12);
    let v = ui.render(&app, m, 0).version;
    assert_eq!(
        ui.dispatch(&mut app, Event::new(v, "field:indent")),
        Ok(Signal::BeginEdit)
    );
    for text in ["-", "9", ""] {
        let doc = ui.render(&app, m, 0);
        assert_eq!(doc.scope, "edit");
        geometry(doc, m);
        let mut e = Event::new(doc.version, "commit");
        e.text = Some(text.into());
        assert!(ui.dispatch(&mut app, e).is_err());
        assert!(!app.dirty());
    }
    let v = ui.render(&app, Metrics::pointer(96, 38), 0).version;
    ui.dispatch(&mut app, Event::new(v, "cancel")).unwrap();
    assert_eq!(ui.render(&app, m, 0).scope, "main");
    assert_eq!(app.form().values()["indent"], Value::Number(2));
    app.send(Intent::on("bold", Action::Focus)).unwrap();
    assert_eq!(ui.render(&app, m, 0).focus, "field:bold");
}

#[test]
fn scrolling_pins_complete_status_and_back_rows_without_splitting_a_target() {
    let mut app = sample();
    let mut surface = Surface::default();
    app.notify("需要在小尺寸屏幕中完整显示的文字。", true);
    for panel in [None, Some(Intent::Panel), Some(Intent::Palette)] {
        if let Some(action) = panel.clone() {
            app.send(action).unwrap();
        }
        let name = if panel.is_some() { "back" } else { "status" };
        for rows in [6, 9, 12, 18, 32, 80] {
            for w in [12, 16, 22, 35, 41, 79, 118] {
                let m = Metrics::touch(w, rows);
                let page = surface.render(&app, m, 0);
                geometry(page, m);
                let separator = page.rows - page.footer;
                assert!(page.footer * 2 <= usize::from(rows));
                if page.footer > 0 {
                    assert_eq!(separator, page.end);
                    assert!(page.region(name).unwrap().rect.y >= separator);
                    for rect in page
                        .ink
                        .iter()
                        .map(|i| i.rect)
                        .chain(page.nodes.iter().map(|n| n.rect))
                    {
                        assert!(rect.end() <= separator || rect.y >= separator);
                    }
                }
                if w == 22 && rows == 12 {
                    assert_ne!(page.footer, 0, "{name}");
                }
            }
        }
        if panel.is_some() {
            app.send(Intent::Back).unwrap();
        }
    }
}

#[test]
fn physical_touch_units_reflow_instead_of_shrinking_the_editor() {
    let app = sample();
    let mut surface = Surface::default();
    for (width, height) in [
        (240, 320),
        (320, 568),
        (390, 844),
        (430, 932),
        (932, 430),
        (1180, 820),
    ] {
        for font in [12f32, 16., 20., 24., 32., 40., 52.] {
            let cell = (font * 0.56).ceil().max(8.).min(width as f32 / 12.);
            let line = (font * 1.5).ceil().max(24.);
            let metrics = Metrics {
                cols: (width as f32 / cell).floor() as u16,
                rows: (height as f32 / line).floor() as u16,
                min_w: (48. / cell).ceil() as u16,
                min_h: (48. / line).ceil() as u16,
            };
            let page = surface.render(&app, metrics, 0);
            geometry(page, metrics);
            for id in [
                "find",
                "save",
                "field:size",
                "inc:size",
                "dec:size",
                "field:name",
            ] {
                let rect = page.region(id).unwrap().rect;
                assert!(rect.w as f32 * cell >= 48. && rect.h as f32 * line >= 48.);
            }
            if width <= 430 {
                assert!(page.region("range:size").is_none());
            }
            if width == 1180 && font == 16. {
                assert!(page.region("range:size").is_some());
            }
        }
    }
}

#[test]
fn terminal_and_window_share_control_positions_relative_to_the_content_origin() {
    let app = sample();
    let mut surface = Surface::default();
    for width in [30, 42, 72, 92, 118] {
        for m in [Metrics::pointer(width, 32), Metrics::touch(width, 32)] {
            let terminal = Scene::terminal(&app, m, 0);
            let window = surface.render(&app, m, 0);
            for id in ["field:size", "inc:indent", "field:name", "field:bold"] {
                let t = terminal.region(id).unwrap();
                let u = window.region(id).unwrap();
                assert_eq!(
                    (t.rect.x, t.rect.y - terminal.start, t.rect.w, t.rect.h),
                    (u.rect.x, u.rect.y - window.start, u.rect.w, u.rect.h)
                );
                assert_eq!(
                    (&t.label, &t.value, t.role, t.checked),
                    (&u.label, &u.value, u.role, u.checked)
                );
            }
        }
    }
}

#[test]
fn dismissals_restore_the_trigger_without_stealing_search_results() {
    let mut app = sample();
    let mut surface = Surface::default();
    let phone = Metrics::touch(40, 24);
    let short = Metrics {
        cols: 18,
        rows: 6,
        min_w: 3,
        min_h: 2,
    };
    let mut press = |app: &mut Session, size, id: &str, text: Option<&str>| {
        let doc = surface.render(app, size, 0);
        geometry(doc, size);
        if id == "back" && size == short {
            let back = doc.region("back").unwrap().rect;
            let search = doc.region("search").unwrap().rect;
            assert_eq!(back.y, search.y);
            assert!(back.x >= search.right());
        }
        let mut event = Event::new(doc.version, id);
        event.text = text.map(ToString::to_string);
        surface.dispatch(app, event).unwrap();
        surface.render(app, size, 0).focus.clone()
    };
    press(&mut app, phone, "find", None);
    assert_eq!(press(&mut app, short, "back", None), "find");
    press(&mut app, phone, "find", None);
    press(&mut app, phone, "search", Some("name"));
    assert_eq!(press(&mut app, phone, "pick:0", None), "field:name");
    press(&mut app, phone, "preview", None);
    assert_eq!(press(&mut app, phone, "key:back", None), "preview");
}

#[test]
fn matching_revisions_cannot_authorize_events_for_another_session() {
    let a = sample();
    let mut b = sample();
    let mut ui = Surface::default();
    let v = ui.render(&a, Metrics::touch(42, 28), 0).version;
    assert_eq!(a.revision(), b.revision());
    assert_eq!(
        ui.dispatch(&mut b, Event::new(v, "inc:indent")),
        Err(Reject::Stale)
    );
    assert!(!b.dirty());
}

#[test]
fn changing_documents_releases_edits_even_with_the_same_field_and_id() {
    let new = || {
        Session::new(
            "reader",
            "阅读",
            vec![Field::text("query", "搜索", "初始", 40)],
        )
        .unwrap()
    };
    for invalidate in [false, true] {
        let mut a = new();
        let b = new();
        let m = Metrics::pointer(80, 22);
        let mut ui = Surface::default();
        let v = ui.render(&a, m, 0).version;
        assert_eq!(
            ui.dispatch(&mut a, Event::new(v, "key:enter")),
            Ok(Signal::BeginEdit)
        );
        assert_eq!(ui.render(&a, m, 0).scope, "edit");
        if invalidate {
            ui.invalidate();
            assert_eq!(ui.render(&a, m, 0).scope, "edit");
            ui.invalidate();
        }
        assert_eq!(ui.render(&b, m, 0).scope, "main");
        assert_eq!(ui.render(&a, m, 0).scope, "main");
        let v = ui.scene().unwrap().version;
        ui.dispatch(&mut a, Event::new(v, "key:enter")).unwrap();
        assert_eq!(ui.render(&a, m, 0).scope, "edit");
        a.load(a.document()).unwrap();
        assert_eq!(ui.render(&a, m, 0).scope, "main");
    }
}

#[test]
fn a_progress_tick_cannot_mask_a_concurrent_refresh() {
    let mut s = Session::new("probe", "任务", vec![Field::button("go", "运行")])
        .unwrap()
        .on_button(|_, _| Response::task("载入", || Update::Progress(25)));
    s.send(Action::Activate).unwrap();
    let ticket = s.progress().unwrap().ticket;
    let mut ui = Surface::default();
    let metrics = Metrics::touch(55, 26);
    let v = ui.render(&s, metrics, 0).version;
    s.advance(ticket).unwrap();
    assert_eq!(ui.render(&s, metrics, 0).version, v, "keep held cancel");
    s.refresh_view();
    s.report(ticket, Update::Progress(50)).unwrap();
    assert_ne!(ui.render(&s, metrics, 0).version, v, "new view");
    assert!(matches!(
        ui.dispatch(&mut s, Event::new(v, "stop")),
        Err(Reject::Stale)
    ));
    assert!(s.progress().is_some());
}
