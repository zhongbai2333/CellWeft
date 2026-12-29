#![cfg(feature = "components")]
use cellweft_core::{
    Bookmark, DialogKind, Signal,
    grid::{Event, Metrics, Surface},
    prelude::*,
};
use std::{cell::Cell, rc::Rc};

fn app() -> Session {
    Session::pages(
        "sample",
        [
            Page::new(
                "home",
                "检索",
                stack(blocks![
                    Field::text("q", "书名", "", 80).transient(),
                    link("find", "查找", "list"),
                    link("direct", "打开指定书", "detail"),
                ]),
            )
            .chrome(Chrome {
                header: false,
                ..Chrome::minimal()
            }),
            Page::new(
                "list",
                "匹配书目",
                stack(blocks![
                    link("first", "第一本", "detail"),
                    link("second", "第二本", "detail"),
                    Field::switch("other", "其余", false),
                    show_if(
                        |s| s.form().flag("other") == Some(true),
                        section("其他书", [Field::button("extra", "更多")])
                    ),
                ]),
            )
            .focus("second")
            .layout(centered(55)),
            Page::new(
                "detail",
                "书籍详情",
                stack(blocks![
                    live_button("download", |s| format!(
                        "下载 · {}",
                        s.form().text("format").unwrap()
                    )),
                    disclosure(
                        "more",
                        "选项",
                        stack(blocks![
                            Field::segmented(
                                "format",
                                "格式",
                                "EPUB",
                                [("EPUB", "EPUB"), ("TXT", "TXT")]
                            )
                            .transient(),
                            disclosure(
                                "nested",
                                "更多",
                                Field::stepper("start", "起始", 1, 1, 90, "章")
                            )
                        ])
                    ),
                    command("tasks", "任务管理", Intent::Tasks)
                ]),
            ),
        ],
    )
    .unwrap()
    .chrome(Chrome::minimal())
    .submit_with("q", "find")
    .unwrap()
}
fn activate(s: &mut Session, id: &str) {
    s.send(Intent::on(id, Action::Activate)).unwrap();
}
fn expanding(s: &mut Session) {
    s.send(Intent::push("detail")).unwrap();
    activate(s, "more");
    activate(s, "nested");
}
#[test]
fn page_stack_restores_by_field_id_after_reflow_and_does_not_leak_hidden_commands() {
    let mut s = app();
    assert_eq!(s.form().focus_id(), Some("q"));
    assert_eq!(s.form().position(), (1, 3));
    s.submit("q", Value::Text("海".into())).unwrap();
    assert_eq!(s.path().collect::<Vec<_>>(), ["home", "list"]);
    assert_eq!(s.form().focus_id(), Some("second"));
    assert_eq!(s.current_placement(), centered(55));
    assert_eq!(
        s.send(Intent::on("download", Action::Activate)),
        Err(Reject::Blocked)
    );
    activate(&mut s, "first");
    assert_eq!(s.page_id(), "detail");
    assert_eq!(s.form().focus_id(), Some("download"));
    assert!(!s.form().visible("start"));
    assert_eq!(
        s.send(Intent::Select {
            id: "format".into()
        }),
        Err(Reject::Blocked)
    );
    s.send(Intent::Palette).unwrap();
    assert!(
        s.dialog()
            .unwrap()
            .items
            .iter()
            .all(|i| i.label != "书名" && i.label != "起始")
    );
    s.send(Intent::Back).unwrap();
    assert_eq!(s.page_id(), "detail");
    let mut surface = Surface::default();
    for m in [Metrics::touch(33, 18), Metrics::pointer(170, 38)] {
        let scene = surface.render(&s, m, 0);
        assert_eq!(scene.page, "detail");
        assert!(scene.can_back && scene.region("back").is_some());
        assert_eq!(scene.focus, "field:download");
        assert_eq!(scene.region("field:more").unwrap().expanded, Some(false));
        assert!(scene.region("field:q").is_none() && scene.region("field:start").is_none());
    }
    s.send(Intent::Back).unwrap();
    assert_eq!(s.form().focus_id(), Some("first"));
    s.send(Intent::Home).unwrap();
    assert_eq!(s.form().focus_id(), Some("find"));
    assert_eq!(s.form().text("q"), Some("海"));
    assert!(!s.document().fields.contains_key("q"));
    assert!(!s.dirty());
}
#[test]
fn editor_and_touch_tokens_expire_even_when_the_same_page_reopens() {
    let (mut s, mut ui, m) = (app(), Surface::default(), Metrics::touch(39, 25));
    let version = ui.render(&s, m, 0).version;
    let first = Event::new(version, "field:q");
    assert_eq!(ui.dispatch(&mut s, first).unwrap(), Signal::BeginEdit);
    let mut commit = Event::new(ui.render(&s, m, 0).version, "commit");
    commit.text = Some("旧输入".into());
    let key = s.view_token().clone();
    s.send(Intent::push("detail")).unwrap();
    s.send(Intent::Home).unwrap();
    assert_ne!(&key, s.view_token());
    assert_eq!(ui.dispatch(&mut s, commit), Err(Reject::Stale));
    assert_eq!(ui.render(&s, m, 0).scope, "main");
    assert_eq!(s.form().text("q"), Some(""));
    assert_eq!(
        ui.dispatch(&mut s, Event::new(version, "field:find")),
        Err(Reject::Stale)
    );
}
#[test]
fn html_style_submit_is_explicit_and_modal_back_is_consumed_exactly_once() {
    let (mut s, mut ui, m) = (app(), Surface::default(), Metrics::pointer(90, 26));
    s.send(Intent::on("q", Action::Set(Value::Text("海".into()))))
        .unwrap();
    assert_eq!(s.page_id(), "home");
    let edit = Event::new(ui.render(&s, m, 0).version, "field:q");
    ui.dispatch(&mut s, edit).unwrap();
    let mut commit = Event::new(ui.render(&s, m, 0).version, "commit");
    commit.text = Some("海".into());
    ui.dispatch(&mut s, commit).unwrap();
    assert_eq!(ui.render(&s, m, 0).page, "list");
    s.send(Intent::Help).unwrap();
    s.send(Intent::Pick { index: 0 }).unwrap();
    assert_eq!(s.page_id(), "list");
    s.send(Intent::Back).unwrap();
    assert_eq!(s.page_id(), "home");
}
#[test]
fn nested_back_collapses_innermost_first_without_undo_or_document_writes() {
    let mut s = app();
    let before = s.document();
    expanding(&mut s);
    s.send(Intent::on("format", Action::Set(Value::Text("TXT".into()))))
        .unwrap();
    assert_eq!(s.form().get("download").unwrap().label, "下载 · TXT");
    s.send(Intent::on("start", Action::Focus)).unwrap();
    s.send(Intent::Back).unwrap();
    assert_eq!(s.form().focus_id(), Some("nested"));
    assert!(!s.form().visible("start"));
    s.send(Intent::Back).unwrap();
    assert_eq!(s.form().focus_id(), Some("more"));
    assert!(!s.form().visible("format"));
    assert_eq!(s.document(), before);
    assert!(!s.can_undo());
    s.send(Intent::Back).unwrap();
    assert_eq!(s.page_id(), "home");
}
#[test]
fn bookmark_roundtrip_restores_safe_structure_but_no_transient_text_or_jobs() {
    let mut s = app();
    s.submit("q", Value::Text("PRIVATE_INTENT".into())).unwrap();
    expanding(&mut s);
    s.send(Intent::on("start", Action::Increase)).unwrap();
    let doc = s.document();
    let saved = serde_json::to_string(&s.bookmark()).unwrap();
    assert!(!saved.contains("PRIVATE_INTENT"));
    let mut t = app();
    t.load(doc).unwrap();
    assert_eq!(t.page_id(), "home");
    let bookmark: Bookmark = serde_json::from_str(&saved).unwrap();
    t.send(Intent::resume(bookmark.clone())).unwrap();
    assert_eq!(t.bookmark(), bookmark);
    assert_eq!(t.form().focus_id(), Some("start"));
    assert_eq!(t.form().number("start"), Some(2));
    assert_eq!(t.form().text("q"), Some(""));
    assert!(t.progress().is_none() && !t.dirty());
    let old = t.view_token().clone();
    for index in 0..6 {
        let mut invalid = bookmark.clone();
        match index {
            0 => invalid.schema = 2,
            1 => invalid.application.push('2'),
            2 => invalid.path = vec!["no-such-page".into()],
            3 => invalid.path = vec!["home".into(), "home".into()],
            4 => {
                invalid.focus.insert("home".into(), "start".into());
            }
            _ => {
                invalid.expanded.insert("other".into());
            }
        };
        assert!(t.restore_bookmark(&invalid).is_err());
        assert_eq!(t.bookmark(), bookmark);
        assert_eq!(&old, t.view_token());
    }
    t.send(Intent::Back).unwrap();
    t.send(Intent::Back).unwrap();
    t.send(Intent::Back).unwrap();
    assert_eq!(t.form().focus_id(), Some("second"));
}
#[test]
fn conditions_remove_complete_subtrees_and_fallback_on_external_refresh() {
    let flag = Rc::new(Cell::new(true));
    let observe = flag.clone();
    let mut s = Session::page(
        "test",
        "测试",
        stack(blocks![
            Field::button("safe", "安全"),
            show_if(
                move |_| observe.get(),
                section("条件", [Field::button("danger", "条件操作")])
            )
        ]),
    )
    .unwrap();
    s.send(Intent::on("danger", Action::Focus)).unwrap();
    flag.set(false);
    s.refresh_view();
    assert_eq!(s.form().focus_id(), Some("safe"));
    let mut surface = Surface::default();
    let grid = surface.render(&s, Metrics::pointer(80, 24), 0);
    assert!(!grid.nodes.iter().any(|n| n.label.contains("条件")));
    assert_eq!(s.form().position(), (1, 1));
    assert_eq!(
        s.send(Intent::on("danger", Action::Activate)),
        Err(Reject::Blocked)
    );
}
#[test]
fn validation_and_undo_can_reveal_fields_on_other_pages() {
    let mut s = app().validate_with(|values| {
        if values["start"] == Value::Number(2) {
            [("start".into(), "不允许 2".into())].into()
        } else {
            Errors::new()
        }
    });
    expanding(&mut s);
    s.send(Intent::on("start", Action::Increase)).unwrap();
    s.send(Intent::on("more", Action::Toggle)).unwrap();
    s.send(Intent::Home).unwrap();
    assert_eq!(s.send(Intent::Save).unwrap(), Signal::None);
    assert_eq!(s.page_id(), "detail");
    assert_eq!(s.form().focus_id(), Some("start"));
    assert!(s.notice().error);
    s.send(Intent::Home).unwrap();
    s.send(Intent::Undo).unwrap();
    assert_eq!(s.page_id(), "detail");
    assert_eq!(s.form().number("start"), Some(1));
    assert!(!s.dirty());
}
#[test]
fn page_replacement_and_pop_to_existing_are_bounded_and_invalid_links_fail_early() {
    let mut s = app();
    for _ in 0..50 {
        s.send(Intent::push("list")).unwrap();
        s.send(Intent::push("detail")).unwrap();
        s.send(Intent::push("list")).unwrap();
        assert_eq!(s.path().collect::<Vec<_>>(), ["home", "list"]);
    }
    s.send(Intent::replace("detail")).unwrap();
    assert_eq!(s.path().collect::<Vec<_>>(), ["home", "detail"]);
    let before = s.bookmark();
    assert_eq!(s.send(Intent::push("removed")), Err(Reject::Missing));
    assert_eq!(s.bookmark(), before);
    assert!(Session::pages("a", [Page::new("p", "P", link("bad", "bad", "missing"))]).is_err());
    assert!(Session::pages("a", [Page::new("p", "P", button("ok", "ok")).focus("bad")]).is_err());
    assert!(
        Session::pages(
            "a",
            [
                Page::new("p", "P", button("a", "A")),
                Page::new("p", "P", button("b", "B"))
            ]
        )
        .is_err()
    );
    assert!(
        Session::pages(
            "a",
            [
                Page::new("p", "P", button("a", "A")),
                Page::new("q", "Q", button("a", "A"))
            ]
        )
        .is_err()
    );
    assert!(Session::page("a", "P", link("bad", "bad", "missing")).is_err());
    assert!(app().submit_with("q", "first").is_err());
}
#[test]
fn hidden_chrome_does_not_leave_phantom_rows_or_commands() {
    let mut s = Session::page("bare", "标题", button("a", "继续"))
        .unwrap()
        .chrome(Chrome::bare());
    let mut surface = Surface::default();
    for m in [
        Metrics::pointer(24, 6),
        Metrics::touch(36, 16),
        Metrics::pointer(180, 42),
    ] {
        let grid = surface.render(&s, m, 0);
        assert_eq!(grid.start, 0);
        assert_eq!(grid.end, grid.rows);
        assert_eq!(
            grid.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
            ["field:a"]
        );
    }
    s.send(Intent::Palette).unwrap();
    assert_eq!(s.dialog().unwrap().kind, DialogKind::Palette);
}

#[test]
fn home_clears_even_a_replaced_root_and_search_can_override_return_focus() {
    let mut s = Session::pages(
        "app",
        [
            Page::new(
                "search",
                "找书",
                stack(blocks![prompt("q", "书名", "", 24), primary("go", "查找")]),
            )
            .return_focus("q"),
            Page::new("list", "列表", link("open", "查看", "book")),
            Page::new("book", "详情", command("home", "再找一本", Intent::Home)),
        ],
    )
    .unwrap()
    .on_button(|_, _| Response::push("list"))
    .submit_with("q", "go")
    .unwrap();
    s.submit("q", Value::Text("abc".into())).unwrap();
    s.send(Intent::Back).unwrap();
    assert_eq!(s.form().focus_id(), Some("q"));
    s.send(Intent::replace("list")).unwrap();
    activate(&mut s, "open");
    activate(&mut s, "home");
    assert_eq!(s.path().collect::<Vec<_>>(), ["search"]);
    assert!(!s.can_go_back());
    assert_eq!(s.form().text("q"), Some("abc"));
    assert!(
        Session::pages(
            "invalid",
            [Page::new("one", "页面", button("a", "动作")).return_focus("b")]
        )
        .is_err()
    );
}

#[test]
fn task_and_navigation_targets_remain_distinct_on_narrow_and_short_screens() {
    use cellweft_core::grid::Scene;
    let mut s = app();
    s.send(Intent::push("detail")).unwrap();
    activate(&mut s, "more");
    let mut host = Surface::default();
    let t = s
        .enqueue(Background::new("混排 ID 71003 导出任务", || {
            Update::Progress(30)
        }))
        .unwrap();
    s.enqueue(Background::new("下一本", || Update::Progress(1)))
        .unwrap();
    for width in [12, 13, 16, 18, 20, 23, 24, 27, 30, 40, 55, 68, 128, 205] {
        for height in [6, 7, 8, 12, 36] {
            let mut options = vec![
                Metrics::touch(width, height),
                Metrics::pointer(width, height),
            ];
            if width >= 16 {
                options.push(Metrics {
                    cols: width,
                    rows: height,
                    min_w: 8,
                    min_h: 4,
                });
            }
            for metrics in options {
                let check = |scene: &Scene, tty: bool| {
                    for id in ["back", "field:more", "field:download", "stop"] {
                        assert!(scene.region(id).is_some(), "{id} {metrics:?} {tty}");
                    }
                    if !tty {
                        assert!(scene.region("tasks").is_some(), "{metrics:?}");
                    }
                    let mut hits = Vec::new();
                    for r in &scene.nodes {
                        assert!(
                            r.rect.right() <= scene.cols
                                && r.rect.end() <= scene.rows
                                && r.rect.w != 0
                                && r.rect.h != 0,
                            "out of bounds {r:?} {metrics:?} tty={tty}"
                        );
                        if !r.actionable() {
                            continue;
                        }
                        assert!(
                            r.rect.h >= usize::from(metrics.min_h) && r.rect.w >= metrics.min_w,
                            "undersize {r:?} {metrics:?} tty={tty}"
                        );
                        for (id, rect) in &hits {
                            let p: &Cells = rect;
                            assert!(
                                r.rect.right() <= p.x
                                    || p.right() <= r.rect.x
                                    || r.rect.end() <= p.y
                                    || p.end() <= r.rect.y,
                                "overlap {id} and {} {metrics:?} tty={tty}",
                                r.id
                            );
                        }
                        hits.push((&r.id, r.rect));
                    }
                };
                check(host.render(&s, metrics, 0), false);
                let terminal = Scene::terminal(&s, metrics, 0);
                check(&terminal, true);
                if metrics.touch_mode() && height < 8 {
                    let title = terminal.region("title").unwrap().rect;
                    let status = terminal.region("progress").unwrap().rect;
                    assert!(title.w >= 2 && status.w >= 2, "{metrics:?}");
                    assert!(title.end() <= status.y, "{metrics:?}");
                    for id in ["back", "stop"] {
                        let key = terminal.region(id).unwrap().rect;
                        for text in [title, status] {
                            assert!(
                                key.right() <= text.x
                                    || text.right() <= key.x
                                    || key.end() <= text.y
                                    || text.end() <= key.y,
                                "{id} covers text in {metrics:?}"
                            );
                        }
                    }
                }
            }
        }
    }
    let m = Metrics::touch(19, 12);
    let scene = host.render(&s, m, 0);
    let before = scene.version;
    let rect = scene.region("tasks").unwrap().rect;
    t.report(&mut s, Update::Progress(99)).unwrap();
    let next = host.render(&s, m, 0);
    assert_eq!(next.version, before);
    assert_eq!(next.region("tasks").unwrap().rect, rect);
}
#[test]
fn custom_title_is_semantic_without_an_extra_header_or_an_extra_stop() {
    let s = Session::pages(
        "app",
        [Page::new(
            "home",
            "首页",
            Section::new("主标题", [section("分组", [prompt("q", "输入", "", 12)])]).as_title(),
        )],
    )
    .unwrap()
    .chrome(Chrome::bare());
    let mut host = Surface::default();
    let scene = host.render(&s, Metrics::touch(24, 12), 0);
    assert_eq!(
        scene
            .nodes
            .iter()
            .filter(|n| n.role == "heading")
            .map(|n| n.level)
            .collect::<Vec<_>>(),
        [Some(1), Some(2)]
    );
    assert_eq!(s.form().position(), (1, 1));
}

#[test]
fn forward_restores_real_frames_never_replays_a_submit_and_forks_on_edit() {
    let calls = Rc::new(Cell::new(0));
    let tracker = calls.clone();
    let mut s = Session::pages(
        "app",
        [
            Page::new(
                "home",
                "查找",
                stack(blocks![
                    prompt("q", "书名", "", 24).transient(),
                    primary("go", "查询")
                ]),
            )
            .return_focus("q"),
            Page::new(
                "list",
                "结果",
                stack([
                    link("first", "第一本", "detail"),
                    link("second", "第二本", "detail"),
                ]),
            ),
            Page::new("detail", "详情", button("run", "执行")),
        ],
    )
    .unwrap()
    .submit_with("q", "go")
    .unwrap()
    .on_button(move |_, _| {
        tracker.set(tracker.get() + 1);
        Response::push("list")
    });
    s.submit("q", Value::Text("A".into())).unwrap();
    activate(&mut s, "second");
    assert_eq!(s.page_depth(), 2);
    s.send(Intent::Back).unwrap();
    s.send(Intent::Back).unwrap();
    assert!(s.can_go_forward());
    let mut host = Surface::default();
    let scene = host.render(&s, Metrics::pointer(50, 20), 0);
    let event = Event::new(scene.version, "key:forward");
    host.dispatch(&mut s, event).unwrap();
    assert_eq!(s.form().focus_id(), Some("second"));
    s.send(Intent::Forward).unwrap();
    assert_eq!(s.page_id(), "detail");
    assert!(!s.can_go_forward());
    s.send(Intent::Back).unwrap();
    s.send(Intent::Back).unwrap();
    s.send(Intent::on("q", Action::Set(Value::Text("B".into()))))
        .unwrap();
    assert!(!s.can_go_forward());
    s.send(Intent::Forward).unwrap();
    assert_eq!(s.page_id(), "home");
    assert_eq!(calls.get(), 1);
}

#[test]
fn submit_errors_reveal_only_transient_ancestors_and_clear_on_related_edits() {
    let probe = || {
        Session::pages(
            "form",
            [
                Page::new("home", "第一页", button("find", "确认")),
                Page::new(
                    "detail",
                    "第二页",
                    stack(blocks![
                        disclosure(
                            "more",
                            "选项",
                            disclosure(
                                "nested",
                                "范围",
                                Field::stepper("start", "起始", 1, 1, 3, "章")
                            )
                        ),
                        Field::switch("other", "其他", false),
                        show_if(
                            |s| s.form().flag("other") == Some(true),
                            button("extra", "更多")
                        ),
                    ]),
                ),
            ],
        )
        .unwrap()
    };
    let mut s = probe().on_button(|_, _| Response::invalid("start", "范围\n无效"));
    activate(&mut s, "find");
    assert_eq!(s.page_id(), "detail");
    assert_eq!(s.form().focus_id(), Some("start"));
    assert_eq!(s.errors()["start"], "范围 无效");
    assert!(s.notice().error && !s.dirty());
    assert_eq!(s.form().flag("more"), Some(true));
    assert_eq!(s.form().flag("nested"), Some(true));
    s.send(Intent::on("start", Action::Increase)).unwrap();
    assert!(s.errors().is_empty());
    let mut hidden = probe().on_button(|_, _| Response::invalid("extra", "需要先开启"));
    activate(&mut hidden, "find");
    assert_eq!(hidden.page_id(), "home");
    assert_eq!(hidden.form().flag("other"), Some(false));
    assert!(hidden.errors().is_empty() && hidden.notice().error);
}

#[test]
fn inactive_pages_do_not_read_dynamic_labels_or_prose_predicates() {
    let labels = Rc::new(Cell::new(0));
    let conditions = Rc::new(Cell::new(0));
    let label = labels.clone();
    let condition = conditions.clone();
    let mut s = Session::pages(
        "app",
        [
            Page::new("home", "首页", link("open", "详情", "report")),
            Page::new(
                "report",
                "详情",
                stack(blocks![
                    show_if(
                        move |_| {
                            condition.set(condition.get() + 1);
                            true
                        },
                        note("没有绑定字段")
                    ),
                    disclosure(
                        "toggle",
                        "选项",
                        live_button("action", move |_| {
                            label.set(label.get() + 1);
                            "生成".into()
                        })
                    ),
                ]),
            ),
        ],
    )
    .unwrap();
    s.refresh_view();
    assert_eq!(conditions.get(), 0);
    assert_eq!(labels.get(), 0);
    activate(&mut s, "open");
    assert!(conditions.get() > 0);
    assert_eq!(labels.get(), 0);
    activate(&mut s, "toggle");
    assert!(labels.get() > 0);
    s.send(Intent::Home).unwrap();
    let previous = (labels.get(), conditions.get());
    s.refresh_view();
    assert_eq!((labels.get(), conditions.get()), previous);
}

#[test]
fn minimal_pages_place_the_alert_on_the_hint_once_even_in_an_offset_group() {
    for id in ["q", "go", "hours"] {
        let mut s = Session::pages(
            "alerts",
            [Page::new(
                "home",
                "检索",
                stack(blocks![
                    lead("本地书库"),
                    paragraph("请先确认检索条件"),
                    prompt("q", "输入书号", "", 16),
                    primary("go", "查找"),
                    Field::stepper("hours", "小时", 1, 1, 8, "h"),
                ]),
            )],
        )
        .unwrap()
        .chrome(Chrome::minimal())
        .on_button(move |_, _| Response::invalid(id, "条件无效"));
        activate(&mut s, "go");
        let mut host = Surface::default();
        for m in [
            Metrics::pointer(80, 28),
            Metrics::touch(34, 16),
            Metrics::touch(16, 12),
        ] {
            let scene = host.render(&s, m, 0);
            let alert = scene.region("status").unwrap();
            let field = scene.region(&format!("field:{id}")).unwrap();
            assert_eq!(alert.role, "status");
            assert_eq!(alert.label, "条件无效");
            // A narrow stepper stacks its adjustment buttons below its display.
            let bottom = scene
                .nodes
                .iter()
                .filter(|n| n.id.rsplit_once(':').is_some_and(|(_, key)| key == id))
                .map(|n| n.rect.end())
                .max()
                .unwrap();
            assert!(field.invalid);
            assert_eq!(alert.rect.y, bottom, "{id} {m:?}");
            assert!(alert.rect.end() <= scene.rows);
            let drawn: String = scene.ink.iter().map(|run| run.text.as_str()).collect();
            assert_eq!(drawn.matches("条件无效").count(), 1, "{id}: {drawn}");
            assert!(scene.ink.iter().all(|r| r.rect.end() <= scene.rows));
        }
        s.notify("无法连接", true);
        let scene = host.render(&s, Metrics::touch(34, 16), 0);
        assert_eq!(scene.region("status").unwrap().label, "无法连接");
    }
}

#[test]
fn shared_insets_survive_dialogs_width_changes_and_extreme_preferences() {
    use cellweft_core::grid::Scene;
    let mut view = Surface::default();
    for value in [0, 1, 2, 4, u16::MAX] {
        let mut s = Session::pages(
            "margins",
            [
                Page::new("a", "检索", link("open", "更多", "b")),
                Page::new(
                    "b",
                    "控制",
                    stack(blocks![
                        prompt("book", "书号或作者", "", 80),
                        button("run", "确认生成本地 EPUB"),
                        Field::stepper("n", "从第几章", 10, 1, 400, "章"),
                        disclosure("opts", "包含附注", Field::switch("add", "启用", true))
                    ]),
                ),
            ],
        )
        .unwrap()
        .chrome(Chrome::minimal())
        .with_layout(centered(68))
        .style(
            Style::default()
                .margins(value, value)
                .gap(2, 1)
                .dialog_width(68)
                .control_padding(value),
        );
        activate(&mut s, "open");
        for width in [12, 14, 15, 16, 17, 19, 23, 24, 30, 46, 64, 68, 69, 103] {
            for m in [Metrics::pointer(width, 12), Metrics::touch(width, 28)] {
                let check = |frame: &Scene| {
                    for i in &frame.ink {
                        assert!(
                            i.rect.right() <= frame.cols && i.rect.end() <= frame.rows,
                            "{m:?} {i:?}"
                        );
                    }
                    let mut targets: Vec<Cells> = vec![];
                    for r in &frame.nodes {
                        let b = r.rect;
                        assert!(
                            b.right() <= frame.cols && b.end() <= frame.rows && b.w > 0 && b.h > 0,
                            "{value} {m:?} {r:?}"
                        );
                        if !r.actionable() {
                            continue;
                        }
                        assert!(
                            b.w >= m.min_w && b.h >= usize::from(m.min_h),
                            "{value} {m:?} {r:?}"
                        );
                        assert!(targets.iter().all(|o| o.right() <= b.x
                            || b.right() <= o.x
                            || b.end() <= o.y
                            || o.end() <= b.y));
                        targets.push(b)
                    }
                };
                let grid = view.render(&s, m, 0);
                check(grid);
                let content = grid.region("field:run").unwrap().rect;
                let pad = value.min(width.min(68).saturating_sub(14) / 2);
                assert_eq!(content.x, (width - width.min(68)) / 2 + pad);
                assert_eq!(content.w, width.min(68) - 2 * pad);
                assert_eq!(grid.region("field:book").unwrap().rect.x, content.x);
                let top = grid.region("back").unwrap().rect.y;
                assert_eq!(
                    top,
                    usize::from(value.min(m.rows / 4).min((m.rows - 8) / 2))
                );
                if width >= 24 {
                    check(&Scene::terminal(&s, m, 0));
                }
                s.send(Intent::Help).unwrap();
                let help = view.render(&s, m, 0);
                check(help);
                let heading = help.region("title").unwrap().rect;
                assert_eq!(
                    (heading.x, heading.y, heading.w),
                    (content.x, top, content.w)
                );
                s.send(Intent::Back).unwrap();
            }
        }
    }
}

#[cfg(feature = "motion")]
#[test]
fn navigation_only_fades_real_page_changes_and_reverses_from_current_brightness() {
    use cellweft_core::grid::{FrameTime, TransitionKind};
    let mut surface = Surface::default();
    let m = Metrics::pointer(96, 25);
    let mut s = app().transitions(Transitions::default());
    let first = surface.render_at(&s, m, FrameTime::at(0));
    let v = first.version;
    assert!(first.transition().is_none());
    s.send(Intent::push("list")).unwrap();
    let page = surface.render_at(&s, m, FrameTime::at(30));
    assert_eq!(page.page, "list");
    assert_eq!(page.next_ms, None, "hosts sample cues locally");
    let cue = page.transition().unwrap();
    assert_eq!(cue.kind, TransitionKind::Page);
    assert_eq!(cue.from_version, v);
    assert_eq!(cue.duration_ms, 272);
    assert_eq!(cue.sample(98).unwrap().progress, 0.125);
    assert_eq!(cue.sample(98).unwrap().shade, 0.225);
    assert_eq!(cue.sample(234).unwrap().shade, 0.225);
    assert_eq!(cue.sample(166).unwrap().shade, 0.9);
    assert!(cue.sample(97).unwrap().outgoing);
    assert!(!cue.sample(166).unwrap().outgoing);
    assert!(cue.sample(302).is_none());
    assert!(
        surface
            .dispatch(&mut s, Event::new(v, "field:find"))
            .is_err()
    );
    s.send(Intent::Back).unwrap();
    let back = surface
        .render_at(&s, m, FrameTime::at(98))
        .transition()
        .unwrap();
    assert_eq!(back.offset_ms, 204);
    assert_eq!(
        back.sample(98).unwrap().shade,
        cue.sample(98).unwrap().shade
    );
    assert!(!back.sample(98).unwrap().outgoing);
    assert!(
        surface
            .render_at(&s, m, FrameTime::at(166))
            .transition()
            .is_none()
    );
    s.send(Intent::Forward).unwrap();
    assert!(
        surface
            .render_at(&s, m, FrameTime::at(170))
            .transition()
            .is_some()
    );
    s.refresh_view();
    assert!(
        surface
            .render_at(&s, m, FrameTime::at(200))
            .transition()
            .is_none()
    );
    s.send(Intent::push("detail")).unwrap();
    let cue = surface
        .render_at(&s, m, FrameTime::at(210))
        .transition()
        .unwrap();
    assert_eq!(cue.offset_ms, 0);
    let b = serde_json::to_value(surface.render_at(&s, m, FrameTime::at(211))).unwrap();
    assert_eq!(b["transition"]["kind"], "page");
    assert_eq!(b["transition"].as_object().unwrap().len(), 4);
    activate(&mut s, "more");
    assert!(
        surface
            .render_at(&s, m, FrameTime::at(260))
            .transition()
            .is_none()
    );
}

#[cfg(feature = "motion")]
#[test]
fn transitions_respect_opt_in_session_boundaries_resize_and_motion_settings() {
    use cellweft_core::grid::FrameTime;
    let mut surface = Surface::default();
    let m = Metrics::touch(40, 24);
    let mut s = app();
    assert!(
        !surface
            .render_at(&s, m, FrameTime::at(0))
            .transition_source()
    );
    s.send(Intent::push("list")).unwrap();
    assert!(
        surface
            .render_at(&s, m, FrameTime::at(1))
            .transition()
            .is_none()
    );
    let mut s = app().transitions(Transitions::default());
    assert!(
        surface
            .render_at(&s, m, FrameTime::at(2))
            .transition()
            .is_none()
    );
    let mut t = app().transitions(Transitions::default().page(100));
    t.send(Intent::push("detail")).unwrap();
    assert!(
        surface
            .render_at(&t, m, FrameTime::at(3))
            .transition()
            .is_none()
    );
    s.continue_transitions_from(&t);
    assert!(
        surface
            .render_at(&s, m, FrameTime::at(4))
            .transition()
            .is_some()
    );
    t.continue_transitions_from(&s);
    assert_eq!(
        surface
            .render_at(&t, m, FrameTime::at(500))
            .transition()
            .unwrap()
            .duration_ms,
        100
    );
    t.send(Intent::Back).unwrap();
    assert!(
        surface
            .render_at(&t, m, FrameTime::at(501).reduced(true))
            .transition()
            .is_none()
    );
    t.send(Intent::Forward).unwrap();
    assert!(
        surface
            .render_at(&t, m, FrameTime::at(530))
            .transition()
            .is_none()
    );
    t.send(Intent::Back).unwrap();
    assert!(
        surface
            .render_at(&t, Metrics::touch(41, 24), FrameTime::at(580))
            .transition()
            .is_none()
    );
    t.send(Intent::Motion).unwrap();
    t.send(Intent::Forward).unwrap();
    assert!(
        !surface
            .render_at(&t, Metrics::touch(41, 24), FrameTime::at(590))
            .transition_source()
    );
    assert!(surface.render(&s, m, 0).transition().is_none());
}

#[cfg(feature = "motion")]
#[test]
fn outgoing_window_is_clipped_scrolled_inert_and_never_serialized_as_a_scene() {
    use cellweft_core::grid::FrameTime;
    let list = stack((0..100).map(|i| button(&format!("doc{i}"), &format!("row-{i:02}"))));
    let mut s = Session::pages(
        "shelf",
        [
            Page::new("one", "书架", list),
            Page::new("two", "详情", button("save-note", "保存")),
        ],
    )
    .unwrap()
    .transitions(Transitions::default());
    let mut surface = Surface::default();
    let m = Metrics::touch(41, 18);
    let old = surface.window_at(&s, m, FrameTime::at(0));
    assert!(old.rows > 100);
    let visible_footer = old.footer;
    let old_rows = old.rows;
    let end = old_rows - visible_footer;
    let scroll = old.region("field:doc50").unwrap().rect.y;
    let footer = old
        .all_ink()
        .filter(|run| run.rect.y >= end)
        .map(|i| (i.rect.y - end, i.text.clone()))
        .collect::<Vec<_>>();
    surface.set_scroll_row(scroll);
    s.send(Intent::push("two")).unwrap();
    let next = surface.window_at(&s, m, FrameTime::at(10));
    let fade = next.window_fade().unwrap();
    assert!(fade.ink.iter().all(|i| i.rect.end() <= 18));
    let painted = fade.ink.iter().map(|i| i.text.as_str()).collect::<String>();
    assert!(painted.contains("row-50"));
    assert!(!painted.contains("row-00"));
    if visible_footer > 0 {
        assert!(!footer.is_empty());
        for (line, text) in footer {
            assert!(
                fade.ink
                    .iter()
                    .any(|i| i.rect.y == 18 - visible_footer + line && i.text == text)
            );
        }
    }
    assert!(!serde_json::to_string(next).unwrap().contains("row-50"));
    assert!(next.region("field:doc50").is_none());
    let v = next.version;
    let patch = surface.animate(&s, v, m, FrameTime::at(146)).unwrap();
    assert!(!patch.fade.unwrap().outgoing);
    assert_eq!(patch.version, v);
    assert!(
        surface
            .scene()
            .unwrap()
            .window_fade()
            .unwrap()
            .ink
            .is_empty()
    );
    let patch = surface.animate(&s, v, m, FrameTime::at(282)).unwrap();
    assert!(patch.next_ms.is_none());
    assert!(patch.fade.is_none());
    assert!(surface.scene().unwrap().window_fade().is_none());
}
