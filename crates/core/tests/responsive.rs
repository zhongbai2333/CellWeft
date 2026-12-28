mod common;
use cellweft_core::{
    Action, Intent, Reject, Signal,
    grid::{Event, Metrics, Scene, Surface},
    prelude::*,
};
use common::geometry;

fn example() -> Session {
    let left = section(
        "正文",
        [
            Field::slider("size", "正文字号", 18, 12, 32, "px").help("排版说明"),
            Field::stepper("indent", "首行缩进", 2, 0, 6, "em"),
        ],
    );
    let right = section(
        "标题",
        [
            Field::segmented(
                "align",
                "标题对齐",
                "l",
                [("l", "居左"), ("c", "居中"), ("r", "居右")],
            ),
            Field::switch("bold", "标题加粗", true),
        ],
    );
    Session::page(
        "demo",
        "工作台",
        stack([
            grid(2, 36, [left, right]),
            section(
                "方案",
                [
                    Field::text("name", "方案名称", "海边 👩‍👩‍👧‍👦 e\u{301}", 40),
                    Field::switch("toc", "目录", false)
                        .switch_style(SwitchStyle::labels("收录", "跳过")),
                ],
            ),
        ]),
    )
    .unwrap()
    .with_layout(workspace().navigation(22).preview(38, 42))
    .style(Style::default().gap(3, 1).switches(SwitchStyle::OnOff))
    .rich_panel("预览", |v| {
        [
            paragraph("第一章")
                .bold()
                .align(Align::Center)
                .tone(Tone::Positive),
            paragraph(format!("{:?}", v["size"])).align(Align::End),
            paragraph("中英文 mixed 👩‍👩‍👧‍👦 e\u{301}\n\n不换状态，只换布局。"),
        ]
    })
}

#[test]
fn columns_continue_growing_and_workspace_preserves_intrinsic_tracks() {
    let app = example();
    let mut ui = Surface::default();
    for w in [
        75, 80, 81, 117, 118, 119, 121, 122, 123, 146, 147, 148, 160, 213, 284, 380, 512, 1000,
    ] {
        for m in [Metrics::pointer(w, 40), Metrics::touch(w, 40)] {
            let d = ui.render(&app, m, 0);
            geometry(d, m);
            assert_eq!(d.cols, w);
            let p = d.panes.unwrap();
            assert_eq!(p.preview.is_some(), w >= 6 + 75 + 3 + 38);
            assert_eq!(p.navigation.is_some(), w >= 6 + 75 + 3 + 38 + 3 + 22);
            assert_eq!(p.navigation.map_or(p.main.x, |a| a.x), 3);
            assert_eq!(p.preview.unwrap_or(p.main).right(), w - 3);
            if let Some(side) = p.preview {
                assert_eq!(p.main.right() + 3, side.x);
                assert!(p.main.w >= 75 && side.w >= 38);
                assert!(d.region("preview:body").unwrap().label.contains("👩‍👩‍👧‍👦"));
            }
            if let Some(nav) = p.navigation {
                assert_eq!(nav.right() + 3, p.main.x);
                assert_eq!(nav.w, 22);
            }
            assert_eq!(
                d.region("field:size").unwrap().rect.y == d.region("field:align").unwrap().rect.y,
                w >= 81
            );
            assert!(d.region("option:align:2").is_some());
            assert_eq!(d.region("preview:open").is_some(), p.preview.is_some());
            let tty = Scene::terminal(&app, m, 0);
            assert_eq!(tty.cols, w);
            for id in [
                "field:indent",
                "field:name",
                "field:toc",
                "inc:size",
                "option:align:1",
            ] {
                let (a, b) = (d.region(id).unwrap(), tty.region(id).unwrap());
                assert_eq!(
                    (a.rect.x, a.rect.w, a.rect.y - d.start),
                    (b.rect.x, b.rect.w, b.rect.y - tty.start)
                );
            }
        }
    }
    let very_wide = ui.render(&app, Metrics::pointer(u16::MAX, u16::MAX), 0);
    assert_eq!(
        very_wide.panes.unwrap().preview.unwrap().right(),
        u16::MAX - 3
    );
    assert!(
        very_wide
            .ink
            .iter()
            .all(|r| r.rect.right() <= very_wide.cols)
    );
}

#[test]
fn navigation_preview_and_editing_survive_reflow_and_reject_old_gestures() {
    let mut app = example();
    let mut ui = Surface::default();
    let wide = Metrics::pointer(224, 48);
    let phone = Metrics::touch(32, 20);
    let original = app.document();
    let old = ui.render(&app, wide, 0).version;
    let v = ui.render(&app, Metrics::pointer(225, 48), 0).version;
    assert_ne!(old, v);
    assert_eq!(
        ui.dispatch(&mut app, Event::new(old, "nav:align")),
        Err(Reject::Stale)
    );
    ui.dispatch(&mut app, Event::new(v, "nav:align")).unwrap();
    assert_eq!(app.form().focus_id(), Some("align"));
    assert_eq!(original, app.document());
    let v = ui.render(&app, wide, 0).version;
    ui.dispatch(&mut app, Event::new(v, "inc:size")).unwrap();
    let d = ui.render(&app, wide, 0);
    let preview = &d.region("preview:body").unwrap().label;
    assert!(preview.contains("19"));
    let v = d.version;
    ui.dispatch(&mut app, Event::new(v, "preview:open"))
        .unwrap();
    let modal = ui.render(&app, phone, 0);
    assert!(modal.panes.is_none() && modal.region("nav:size").is_none());
    assert_eq!(
        modal.region("description").unwrap().label,
        app.dialog().unwrap().body
    );
    let v = modal.version;
    ui.dispatch(&mut app, Event::new(v, "back")).unwrap();
    let d = ui.render(&app, phone, 0);
    assert_eq!(d.focus, "preview");
    assert!(d.panes.unwrap().preview.is_none());
    let v = d.version;
    assert_eq!(
        ui.dispatch(&mut app, Event::new(v, "field:name")),
        Ok(Signal::BeginEdit)
    );
    let d = ui.render(&app, wide, 0);
    assert_eq!(d.scope, "edit");
    let v = d.version;
    let mut edit = Event::new(v, "commit");
    edit.text = Some("新方案".into());
    ui.dispatch(&mut app, edit).unwrap();
    assert_eq!(ui.render(&app, phone, 0).focus, "field:name");
    app.send(Intent::Undo).unwrap();
    app.send(Intent::Undo).unwrap();
    assert_eq!(app.document(), original);
    assert!(!app.dirty());
}

#[test]
fn split_dashboard_frame_and_centering_are_local_and_exact() {
    let root = split(
        frame(section("左", [Field::switch("a", "开关", true)]))
            .border(Border::Double)
            .padding(2, 1),
        dashboard(22, ["b", "c", "d"].map(|id| Field::button(id, id))),
    )
    .ratio(2, 1)
    .minimums(28, 24);
    let mut app = Session::page("layout", "布局", root)
        .unwrap()
        .with_layout(fluid())
        .style(Style::default().margin(0).gap(3, 1));
    let initial = app.document();
    let mut ui = Surface::default();
    for w in [16, 24, 46, 54, 55, 56, 81, 143, 217, 218, 219, 220, 285] {
        let m = Metrics::touch(w, 32);
        let doc = ui.render(&app, m, 0);
        geometry(doc, m);
        let a = doc.region("field:a").unwrap().rect;
        let b = doc.region("field:b").unwrap().rect;
        assert_eq!(a.y > b.y, w >= 55, "width {w}");
        if w >= 55 {
            assert_eq!(b.x, ((w - 3) * 2 / 3).clamp(28, w - 3 - 24) + 3);
            assert_eq!(a.x, 3);
            assert!(doc.ink.iter().any(|ink| ink.text == "╔"));
        }
        if w >= 219 {
            let c = doc.region("field:c").unwrap().rect;
            let d = doc.region("field:d").unwrap().rect;
            assert_eq!(b.right() + 3, c.x);
            assert_eq!(c.right() + 3, d.x);
            assert_eq!(d.right(), w);
            assert!(b.w.abs_diff(d.w) <= 1);
        }
    }
    let v = ui.render(&app, Metrics::pointer(300, 50), 0).version;
    app = app.with_layout(centered(81));
    assert_eq!(
        ui.dispatch(&mut app, Event::new(v, "field:a")),
        Err(Reject::Stale)
    );
    let center = ui.render(&app, Metrics::pointer(300, 50), 0);
    assert_eq!(center.cols, 300);
    assert_eq!(center.panes.unwrap().main.x, 109);
    assert_eq!(center.panes.unwrap().main.w, 81);
    let top = center.start;
    app = app.with_layout(fullscreen());
    let full = ui.render(&app, Metrics::pointer(300, 50), 0);
    assert_eq!(full.panes.unwrap().main.w, 300);
    assert!(full.start < top && full.region("save").is_some());
    assert_eq!(app.document(), initial);
    assert!(Session::page("x", "片", split(paragraph("a"), paragraph("b")).ratio(1, 0)).is_err());
    assert!(
        Session::page(
            "x",
            "片",
            split(paragraph("a"), paragraph("b")).minimums(11, 14)
        )
        .is_err()
    );
}

#[test]
fn responsive_overrides_are_reversible_and_never_weaken_touch_minima() {
    let app = example()
        .style(Style::default().text_scale(140))
        .responsive(|screen, page| {
            if screen.cols < 90 {
                page.layout = fullscreen();
                page.style.density = Density::Compact;
                page.style.text_scale = 75;
                page.style.symbols = Symbols::ascii();
            } else if screen.rows >= 32 {
                page.style.density = Density::Comfortable;
                page.style.row_gap = 1;
            }
        });
    let mut ui = Surface::default();
    let m = Metrics::pointer(235, 48);
    let a = ui.render(&app, m, 0).panes.unwrap();
    for width in 16..=210 {
        let m = Metrics {
            cols: width,
            rows: 37,
            min_w: 8,
            min_h: 3,
        };
        let d = ui.render(&app, m, 0);
        geometry(d, m);
        assert_eq!(d.page_layout == PageLayout::Fullscreen, width < 90);
        assert_eq!(app.resolve(m).style.text_scale, 140);
        if width < 90 {
            assert_eq!(d.region("field:size").unwrap().help, "排版说明");
            assert!(!d.ink.iter().any(|r| r.text == "排"));
        }
    }
    assert_eq!(ui.render(&app, m, 0).panes.unwrap(), a);
    assert_eq!(app.appearance().row_gap, 0);
    assert!(matches!(app.page_layout(), PageLayout::Workspace(_)));
}

#[test]
fn local_symbols_colors_and_text_keep_the_original_roles() {
    let mut app = Session::page(
        "style",
        "风格",
        stack([
            Block::from(
                paragraph("Read 🌊\n第二行")
                    .align(Align::End)
                    .measure(22)
                    .bold()
                    .tone(Tone::Positive),
            ),
            Field::switch("s", "切换", true).tone(Tone::Warning).into(),
            Field::switch("t", "目录", false)
                .switch_style(SwitchStyle::labels("YES", "NO"))
                .into(),
            Field::switch("r", "值", true).read_only().into(),
            Field::button("z", "禁用").disabled().into(),
        ]),
    )
    .unwrap()
    .with_layout(fluid())
    .style(Style {
        symbols: Symbols {
            focus: '海',
            modified: '~',
            ..Symbols::ascii()
        },
        highlight: Highlight::Marker,
        switches: SwitchStyle::OnOff,
        ..Style::default()
    });
    let mut ui = Surface::default();
    let m = Metrics::pointer(111, 34);
    let d = ui.render(&app, m, 0);
    assert_eq!(app.appearance().symbols.focus, '>');
    assert!(d.ink.iter().any(|r| r.text == "[ ON ]"));
    assert!(d.ink.iter().any(|r| r.text == "NO"));
    assert_eq!(d.region("text:0").unwrap().label, "Read 🌊\n第二行");
    let r = d.region("text:0").unwrap().rect;
    let last = d.ink.iter().find(|run| run.text == "行").unwrap();
    assert_eq!(last.rect.right(), r.x + (r.w - 22) / 2 + 22);
    assert!(last.bold && last.color == app.theme().positive);
    let switch = d.region("field:s").unwrap();
    assert_eq!(switch.role, "switch");
    assert_eq!(switch.checked, Some(true));
    assert_eq!(switch.value, "开启");
    assert!(d.region("field:z").unwrap().disabled);
    assert_eq!(d.region("field:r").unwrap().role, "read");
    app.send(Intent::on("t", Action::Toggle)).unwrap();
    let d = ui.render(&app, m, 0);
    assert!(d.ink.iter().any(|r| r.text == "YES"));
    assert!(d.ink.iter().any(|r| r.text.contains('~')));
    assert!(
        d.ink
            .iter()
            .any(|r| r.text == "切" && r.color == d.theme.warning)
    );
    assert_eq!(d.region("field:t").unwrap().checked, Some(true));
}

#[test]
fn previews_render_lazily_once_per_draft_and_rewrap_on_resize() {
    use std::{cell::Cell, rc::Rc};
    let calls = Rc::new(Cell::new(0));
    let mut app = example().panel("预览", {
        let calls = calls.clone();
        move |v| {
            calls.set(calls.get() + 1);
            format!("{:?}\n{}", v["size"], "留白".repeat(22))
        }
    });
    let mut ui = Surface::default();
    ui.render(&app, Metrics::touch(42, 30), 0);
    assert_eq!(calls.get(), 0);
    let wide = Metrics::pointer(260, 50);
    let lines = ui
        .render(&app, wide, 0)
        .region("preview:body")
        .unwrap()
        .rect
        .h;
    app.send(Intent::on("toc", Action::Focus)).unwrap();
    app.send(Intent::CycleTheme).unwrap();
    let reflow = ui
        .render(&app, Metrics::pointer(148, 36), 1)
        .region("preview:body")
        .unwrap()
        .rect
        .h;
    assert!(reflow > lines);
    app.send(Intent::Panel).unwrap();
    app.send(Intent::Back).unwrap();
    assert_eq!(calls.get(), 1);
    for (i, event) in [
        Intent::on("size", Action::Increase),
        Intent::Undo,
        Intent::Redo,
    ]
    .into_iter()
    .enumerate()
    {
        app.send(event).unwrap();
        ui.render(&app, wide, 0);
        assert_eq!(calls.get(), 2 + i);
    }
    app.send(Intent::Discard).unwrap();
    app.send(Intent::Pick { index: 1 }).unwrap();
    assert!(
        ui.render(&app, wide, 0)
            .region("preview:body")
            .unwrap()
            .label
            .contains("18")
    );
    let doc = app.document();
    app.load(doc).unwrap();
    ui.render(&app, wide, 0);
    assert_eq!(calls.get(), 6);
}

#[test]
fn motion_never_reflows_the_document_or_moves_hit_targets() {
    let mut app = Session::new("ink", "作品", vec![Field::switch("x", "启用", false)])
        .unwrap()
        .artwork(Art {
            frames: &["a", "a\nb\nc", "", "d"],
        });
    let mut ui = Surface::default();
    let m = Metrics::pointer(180, 40);
    let mut first = None;
    for phase in 0..=5 {
        let d = ui.render(&app, m, phase);
        assert!(d.animated);
        let shape = (
            d.version,
            d.rows,
            d.end,
            d.panes,
            d.nodes
                .iter()
                .map(|n| (n.id.clone(), n.rect))
                .collect::<Vec<_>>(),
        );
        assert_eq!(&shape, first.get_or_insert_with(|| shape.clone()));
    }
    app.send(Intent::Motion).unwrap();
    assert!(!ui.render(&app, m, 1).animated);
    app.send(Intent::Motion).unwrap();
    app = app.artwork(Art {
        frames: &["a", "一二三四五六七八九十一二三四五六七八九十"],
    });
    for phase in 0..2 {
        assert!(!ui.render(&app, Metrics::pointer(96, 40), phase).animated);
        assert!(ui.render(&app, m, phase).animated);
    }
}

#[test]
fn extreme_gaps_padding_and_touch_targets_never_steal_content_cells() {
    let tree = frame(
        split(
            section(
                "主栏",
                [Field::stepper("size", "长标签的字号", 12, 8, 28, "px")],
            ),
            section("副栏", [Field::switch("x", "启用", false)]),
        )
        .minimums(12, 12),
    )
    .padding(4, 1);
    let mut app = Session::page("check", "布局", tree)
        .unwrap()
        .panel("面板", |_| "预览".to_string());
    let mut ui = Surface::default();
    for policy in [
        fluid(),
        fullscreen(),
        centered(4),
        PageLayout::Auto,
        workspace().into(),
        workspace()
            .navigation(u16::MAX)
            .preview(12, u16::MAX)
            .into(),
    ] {
        for gap in [0, 3, u16::MAX] {
            let mut style = Style::default().gap(gap, 2).value_width(u16::MAX);
            if gap == u16::MAX {
                style.margin = Some(28);
            }
            app = app.with_layout(policy).style(style);
            for w in [
                16, 17, 22, 24, 26, 27, 32, 42, 61, 90, 117, 119, 128, 167, 200, 340, 512,
            ] {
                for m in [
                    Metrics::pointer(w, 7),
                    Metrics::touch(w, 18),
                    Metrics {
                        cols: w,
                        rows: 42,
                        min_w: 8,
                        min_h: 4,
                    },
                ] {
                    let scene = ui.render(&app, m, 0);
                    geometry(scene, m);
                    assert!(scene.region("field:size").is_some());
                    assert!(scene.region("field:x").is_some());
                    assert!(scene.region("preview").is_some());
                }
            }
        }
    }
}

#[test]
fn auto_density_measures_wrapped_tracks_and_respects_the_frame_budget() {
    let blocks = (0..6).map(|i| Field::switch(&format!("x{i}"), "开关", true).help("辅助说明"));
    let app = Session::page(
        "demo",
        "选项",
        frame(grid(2, 34, blocks)).border(Border::Rounded),
    )
    .unwrap()
    .with_layout(fluid());
    let mut ui = Surface::default();
    for (width, rows, details) in [
        (82, 18, true),
        (82, 17, false),
        (79, 18, false),
        (79, 24, true),
    ] {
        let m = Metrics::pointer(width, rows);
        let d = ui.render(&app, m, 0);
        geometry(d, m);
        assert_eq!(
            d.ink.iter().filter(|i| i.text == "辅").count(),
            if details { 6 } else { 0 },
            "{width}x{rows}"
        );
        assert_eq!(d.region("field:x0").unwrap().help, "辅助说明");
        assert_eq!(d.ink.iter().filter(|i| i.text == "╭").count(), 1);
    }
}

#[test]
fn line_runs_stay_continuous_across_the_entire_abi_width() {
    let app = Session::page("demo", "布局", frame(paragraph("x")).border(Border::Double))
        .unwrap()
        .with_layout(fullscreen());
    let m = Metrics::pointer(u16::MAX, 300);
    let scene = Scene::terminal(&app, m, 0);
    geometry(&scene, m);
    assert_eq!(scene.cols, u16::MAX);
    let rules: Vec<_> = scene
        .ink
        .iter()
        .filter(|i| i.text.starts_with('═'))
        .collect();
    assert_eq!(rules.len(), 2);
    for run in rules {
        assert_eq!(run.rect.w, u16::MAX - 2);
        assert_eq!(run.rect.w as usize, run.text.chars().count());
        assert_eq!(run.strokes, [[0, 5, 12, 5], [0, 7, 12, 7]]);
    }
    assert!(scene.ink.len() < 100);
    for run in &scene.ink {
        assert!(run.strokes.iter().flatten().all(|p| *p <= 12));
    }
}

#[test]
fn touch_terminal_reserves_space_for_headers_dialogs_and_task_controls() {
    use cellweft_core::{Response, Update};
    let mut app = Session::new(
        "test",
        "TUI",
        vec![
            Field::switch("wrap", "自动换行", true),
            Field::button("job", "检查"),
        ],
    )
    .unwrap()
    .on_button(|_, _| Response::task("检查", || Update::Progress(25)))
    .panel("预览", |_| "行\n".repeat(15));
    for policy in [fullscreen(), centered(12), PageLayout::Auto] {
        app = app
            .with_layout(policy)
            .style(Style::default().dialog_width(12));
        for rows in 6..=17 {
            for cols in [24, 35, 40, 120] {
                let m = Metrics::touch(cols, rows);
                let check = |s: &Session, key: &str| {
                    let scene = Scene::terminal(s, m, 0);
                    geometry(&scene, m);
                    let fixed = scene.start + scene.rows - scene.end;
                    assert!(fixed + 2 <= usize::from(rows), "{m:?} {}", scene.scope);
                    assert!(scene.region(key).is_some(), "{m:?} {key}");
                };
                check(&app, "quit");
                for dialog in [Intent::Palette, Intent::Help, Intent::Panel] {
                    app.send(dialog).unwrap();
                    check(&app, "back");
                    app.send(Intent::Back).unwrap();
                }
                app.send(Intent::on("job", Action::Activate)).unwrap();
                check(&app, "stop");
                app.send(Intent::CancelTask).unwrap();
            }
        }
    }
}
