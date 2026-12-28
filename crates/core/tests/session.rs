use cellweft_core::*;

fn fixture() -> Session {
    Session::new(
        "lab",
        "实验",
        vec![
            Field::text("name", "姓名", "松", 20),
            Field::choice("language", "语言", "zh", [("zh", "中文"), ("en", "英语")]),
            Field::stepper("count", "数量", 0, 0, 2, "本"),
            Field::button("job", "检查"),
        ],
    )
    .unwrap()
    .validate_with(|v| {
        if matches!(&v["name"],Value::Text(s) if s.trim().is_empty()) {
            Errors::from([("name".into(), "请填写姓名".into())])
        } else {
            Errors::new()
        }
    })
    .on_button(|_, _| Response::task("检查", || Update::Progress(10)))
}

#[test]
fn dialog_scopes_and_empty_search() {
    let mut s = fixture();
    s.send(Action::Next).unwrap();
    s.send(Intent::Palette).unwrap();
    let mut selected = 0;
    for _ in 0..s.dialog().unwrap().items.len() {
        s.send(Action::Next).unwrap();
        selected = s.dialog().unwrap().index;
    }
    assert_eq!(selected, 0);
    assert_eq!(
        s.send(Intent::on("count", Action::Increase)),
        Err(Reject::Blocked)
    );
    s.send(Intent::Filter {
        query: "不匹配".into(),
    })
    .unwrap();
    assert_eq!(s.send(Action::Activate), Err(Reject::NoFocus));
    s.send(Intent::Back).unwrap();
    assert_eq!(s.form().focus_id(), Some("language"));
    s.send(Intent::Palette).unwrap();
    s.send(Intent::Filter {
        query: "数量".into(),
    })
    .unwrap();
    s.send(Action::Activate).unwrap();
    assert_eq!(s.form().focus_id(), Some("count"));
    s.send(Intent::Select {
        id: "language".into(),
    })
    .unwrap();
    s.send(Intent::Pick { index: 1 }).unwrap();
    assert_eq!(s.form().current().unwrap().control.formatted(), "英语");
    assert_eq!(s.send(Intent::Pick { index: 1 }), Err(Reject::Stale));
}
#[test]
fn invalid_save_retry_and_discard() {
    let mut s = fixture();
    let before = s.document();
    s.send(Action::Set(Value::Text(String::new()))).unwrap();
    s.send(Action::Next).unwrap();
    assert_eq!(s.send(Intent::Save).unwrap(), Signal::None);
    assert!(s.notice().error);
    assert_eq!(s.form().focus_id(), Some("name"));
    assert!(s.dirty());
    s.send(Intent::Undo).unwrap();
    assert_eq!(s.document(), before);
    s.send(Intent::Redo).unwrap();
    assert!(s.dirty());
    s.send(Action::Set(Value::Text("更正".into()))).unwrap();
    let Signal::Store(doc) = s.send(Intent::Save).unwrap() else {
        panic!()
    };
    s.notify("写入失败", true);
    assert!(s.dirty());
    let Signal::Store(retry) = s.send(Intent::Save).unwrap() else {
        panic!()
    };
    assert_eq!(doc, retry);
    s.send(Intent::CycleTheme).unwrap();
    s.stored(doc.clone()).unwrap();
    assert!(s.dirty());
    s.send(Intent::Discard).unwrap();
    s.send(Action::Activate).unwrap();
    assert!(s.dirty());
    s.send(Intent::Discard).unwrap();
    s.send(Intent::Pick { index: 1 }).unwrap();
    assert!(!s.dirty());
    assert_eq!(s.document(), doc);
    assert!(!s.screen(0).can_undo);
}
#[test]
fn cancelled_tasks_and_late_results() {
    let mut s = fixture();
    let run = Intent::on("job", Action::Activate);
    s.send(run.clone()).unwrap();
    let old = s.progress().unwrap().ticket;
    s.advance(old).unwrap();
    let serial = s.notice().serial;
    s.report(old, Update::Progress(24)).unwrap();
    assert_eq!(s.notice().serial, serial);
    assert_eq!(s.report(old, Update::Progress(10)), Err(Reject::Limit));
    s.report(old, Update::Progress(25)).unwrap();
    assert_ne!(s.notice().serial, serial);
    s.send(Intent::CancelTask).unwrap();
    s.send(run.clone()).unwrap();
    let new = s.progress().unwrap().ticket;
    assert_ne!(old, new);
    assert_eq!(
        s.report(old, Update::Done("过期".into())),
        Err(Reject::Stale)
    );
    assert_eq!(s.progress().unwrap().ticket, new);
    assert_eq!(s.send(run), Err(Reject::Busy));
    s.report(new, Update::Failed("离线".into())).unwrap();
    assert!(s.screen(0).can_retry);
    s.send(Intent::Retry).unwrap();
    let t = s.progress().unwrap().ticket;
    s.report(t, Update::Done("成功".into())).unwrap();
    assert_eq!(s.notice().text, "成功");
    assert!(s.progress().is_none());
}
#[test]
fn import_never_partially_updates() {
    let mut s = fixture();
    let before = s.document();
    for i in 0..5 {
        let mut bad = before.clone();
        bad.preferences.motion = false;
        match i {
            0 => bad.schema = 100,
            1 => bad.application = "other".into(),
            2 => bad.preferences.theme = usize::MAX,
            3 => {
                bad.fields.insert("name".into(), Value::Text(String::new()));
            }
            _ => {
                bad.fields.insert("name".into(), Value::Number(2));
            }
        }
        assert!(s.load(bad).is_err());
        assert_eq!(s.document(), before);
    }
}
#[test]
fn no_wire_bypass_for_confirmations() {
    for op in ["confirm_discard", "confirm_quit"] {
        assert!(serde_json::from_value::<Intent>(serde_json::json!({"op":op})).is_err());
    }
    let mut s = fixture();
    s.send(Intent::Art).unwrap();
    s.send(Intent::Quit).unwrap();
    assert_eq!(s.send(Action::Activate).unwrap(), Signal::None);
    assert!(s.dirty());
    s.send(Intent::Quit).unwrap();
    assert_eq!(s.send(Intent::Pick { index: 1 }).unwrap(), Signal::Exit);
}

#[test]
fn host_exit_warning_is_transient_and_starts_at_the_safe_choice() {
    let mut s = fixture();
    let document = s.document();
    s.set_exit_warning(Some("导出仍在写文件。"));
    assert_eq!(s.document(), document);
    assert!(!s.dirty());
    s.send(Intent::Discard).unwrap();
    assert!(s.dialog().is_none());
    assert_eq!(s.send(Intent::Quit).unwrap(), Signal::None);
    assert_eq!(s.dialog().unwrap().body, "导出仍在写文件。");
    assert_eq!(s.send(Action::Activate).unwrap(), Signal::None);
    assert!(s.dialog().is_none());

    s.send(Intent::Quit).unwrap();
    s.send(Action::Next).unwrap();
    s.set_exit_warning(Some("导出仍在写文件。"));
    assert_eq!(s.dialog().unwrap().index, 1);
    let mut surface = grid::Surface::default();
    let frame = surface.render(&s, grid::Metrics::pointer(80, 24), 0);
    let old_exit = grid::Event::new(frame.version, "pick:1");
    s.set_exit_warning(Some("另一个任务仍在运行。"));
    assert_eq!(s.dialog().unwrap().index, 0);
    assert_eq!(surface.dispatch(&mut s, old_exit), Err(Reject::Stale));
    s.send(Action::Next).unwrap();
    s.set_exit_warning(None);
    assert_eq!(s.dialog().unwrap().index, 0);
    assert!(!s.dialog().unwrap().body.contains("仍在运行"));
    s.send(Intent::Back).unwrap();
    assert_eq!(s.send(Intent::Quit).unwrap(), Signal::Exit);
}

#[test]
fn host_exit_warning_preserves_unsaved_changes_and_accepts_explicit_exit() {
    let mut s = fixture();
    s.set_exit_warning(Some("任务会中止。"));
    s.send(Intent::Art).unwrap();
    s.send(Intent::Quit).unwrap();
    let d = s.dialog().unwrap();
    assert!(d.body.contains("任务会中止"));
    assert!(d.title.contains("修改"));
    assert_eq!(s.send(Intent::Pick { index: 1 }).unwrap(), Signal::Exit);
}

#[test]
fn task_snapshot_expires_on_change_but_not_on_focus_or_theme() {
    let mut s = fixture();
    s.send(Intent::on("count", Action::Increase)).unwrap();
    for edit in [
        Intent::Undo,
        Intent::Redo,
        Intent::on("count", Action::Decrease),
    ] {
        s.send(Intent::on("job", Action::Activate)).unwrap();
        let t = s.progress().unwrap().ticket;
        s.send(Intent::CycleTheme).unwrap();
        s.send(Action::Previous).unwrap();
        s.advance(t).unwrap();
        s.send(edit).unwrap();
        assert!(s.progress().is_none());
        assert_eq!(s.report(t, Update::Done("late".into())), Err(Reject::Stale));
        assert!(s.screen(0).can_retry);
        s.send(Intent::Retry).unwrap();
        assert!(s.progress().unwrap().ticket > t);
        s.send(Intent::CancelTask).unwrap();
    }
}

#[test]
fn invalid_worker_progress_terminates_instead_of_spinning() {
    let mut s = fixture().on_button(|_, _| Response::task("bad", || Update::Progress(150)));
    s.send(Intent::on("job", Action::Activate)).unwrap();
    let t = s.progress().unwrap().ticket;
    s.advance(t).unwrap();
    assert!(s.progress().is_none());
    assert!(s.screen(0).can_retry && s.notice().error);
}

#[test]
fn missing_values_are_initialized_from_factory_defaults_on_each_load() {
    let mut s = fixture();
    let mut doc = s.document();
    doc.fields.insert("count".into(), Value::Number(2));
    s.load(doc.clone()).unwrap();
    doc.fields.remove("count");
    s.load(doc).unwrap();
    assert_eq!(s.form().values()["count"], Value::Number(0));
    assert!(!s.dirty());
}

#[test]
fn repeated_actions_keep_all_invariants() {
    let mut seed = 23_u32;
    let mut s = fixture();
    for _ in 0..1500 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let intent = match seed % 15 {
            0 => Action::Increase.into(),
            1 => Action::Decrease.into(),
            2 => Action::Activate.into(),
            3 => Action::Next.into(),
            4 => Action::Previous.into(),
            5 => Intent::Save,
            6 => Intent::Undo,
            7 => Intent::Redo,
            8 => Intent::Discard,
            9 => Intent::Back,
            10 => Intent::Palette,
            11 => Intent::Filter {
                query: "语".into()
            },
            12 => Intent::Pick { index: 1 },
            13 => Intent::CancelTask,
            _ => Intent::CycleTheme,
        };
        if let Ok(Signal::Store(d)) = s.send(intent) {
            s.stored(d).unwrap()
        }
        assert!(s.form().current().is_some());
        if let Some(d) = s.dialog() {
            assert!(d.items.is_empty() || d.index < d.items.len())
        }
        assert_eq!(
            s.screen(0).form.nodes.iter().filter(|n| n.focused).count(),
            1
        );
        assert!(matches!(s.form().values()["count"], Value::Number(0..=2)));
    }
}

#[test]
fn completion_refreshes_an_open_preview_without_editing_the_document() {
    use std::{cell::Cell, rc::Rc};
    let result = Rc::new(Cell::new("尚未查询"));
    let mut s = Session::new("live", "检索", vec![Field::button("go", "查询")])
        .unwrap()
        .panel("结果", {
            let result = result.clone();
            move |_| result.get().to_owned()
        })
        .on_button(move |_, _| {
            let result = result.clone();
            Response::task("查询", move || {
                result.set("两条结果");
                Update::Done("已完成".into())
            })
        });
    s.send(Action::Activate).unwrap();
    let ticket = s.progress().unwrap().ticket;
    s.send(Intent::Panel).unwrap();
    assert_eq!(s.dialog().unwrap().body, "尚未查询");
    s.advance(ticket).unwrap();
    assert_eq!(s.dialog().unwrap().body, "两条结果");
    s.send(Intent::Back).unwrap();
    s.send(Intent::Panel).unwrap();
    assert_eq!(s.dialog().unwrap().body, "两条结果");
    assert!(!s.dirty());
    assert_eq!(s.form().focus_id(), Some("go"));
}

#[test]
fn shared_inbox_routes_only_to_the_owner_and_current_attempt() {
    let start = || {
        let mut s = Session::new("app", "任务", vec![Field::button("go", "开始")])
            .unwrap()
            .on_button(|_, _| Response::task("刷新", || Update::Progress(1)));
        s.send(Action::Activate).unwrap();
        s
    };
    let (mut a, mut b) = (start(), start());
    assert_eq!(a.progress().unwrap().ticket, b.progress().unwrap().ticket);
    let token = a.task_token().unwrap();
    let (returned, msg) = std::thread::spawn(move || (token, Update::Done("旧结果".into())))
        .join()
        .unwrap();
    let initial = b.revision();
    assert_eq!(returned.report(&mut b, msg.clone()), Err(Reject::Stale));
    assert_eq!(b.revision(), initial);
    returned
        .report(&mut a, Update::Failed("失败".into()))
        .unwrap();
    a.send(Intent::Retry).unwrap();
    let renewed = a.task_token().unwrap();
    assert_ne!(renewed, returned);
    assert_eq!(returned.report(&mut a, msg.clone()), Err(Reject::Stale));
    renewed
        .report(&mut a, Update::Done("当前任务".into()))
        .unwrap();
    assert!(a.task_token().is_none());
    let cancelled = b.task_token().unwrap();
    b.send(Intent::CancelTask).unwrap();
    assert_eq!(cancelled.report(&mut b, msg), Err(Reject::Stale));
}

#[test]
fn refresh_external_cache_preserves_focus_validation_and_undo() {
    use std::{cell::Cell, rc::Rc};
    let cache = Rc::new(Cell::new("旧"));
    let data = cache.clone();
    let mut s = fixture().panel("最新信息", move |_| data.get().to_owned());
    s.send(Intent::on(
        "name",
        Action::Set(Value::Text("新名字".into())),
    ))
    .unwrap();
    s.send(Intent::Panel).unwrap();
    let before = s.document();
    let token = s.token().clone();
    let rev = s.revision();
    cache.set("新");
    s.refresh_view();
    assert_ne!(s.revision(), rev);
    assert_eq!(s.dialog().unwrap().body, "新");
    assert_eq!(s.token(), &token);
    assert_eq!(s.document(), before);
    assert!(s.dirty() && s.can_undo());
    s.send(Intent::Back).unwrap();
    s.send(Intent::Undo).unwrap();
    assert!(!s.dirty());
}

#[cfg(feature = "components")]
#[test]
fn transient_query_is_explicitly_available_without_entering_the_document() {
    let session = || {
        Session::new(
            "app",
            "搜索",
            vec![
                Field::text("lookup", "输入", "", 30).transient(),
                Field::button("go", "提交"),
            ],
        )
        .unwrap()
    };
    for extended in [true, false] {
        let mut s = if extended {
            session()
                .on_form_button(|_, form| Response::Message(form.text("lookup").unwrap().into()))
        } else {
            session().on_button(|_, values| {
                assert!(!values.contains_key("lookup"));
                Response::Message("普通回调".into())
            })
        };
        s.send(Intent::on(
            "lookup",
            Action::Set(Value::Text("临时输入".into())),
        ))
        .unwrap();
        s.send(Intent::on("go", Action::Activate)).unwrap();
        assert_eq!(
            s.notice().text,
            if extended {
                "临时输入"
            } else {
                "普通回调"
            }
        );
        assert!(!s.document().fields.contains_key("lookup"));
        assert!(!s.dirty() && !s.can_undo());
    }
}

#[cfg(feature = "components")]
#[test]
fn a_preview_tracks_transient_input_and_command_errors_are_announced() {
    let mut s = Session::new(
        "lookup",
        "书目",
        vec![
            Field::text("query", "检索", "", 50).transient(),
            Field::button("start", "查询"),
        ],
    )
    .unwrap()
    .form_panel("预览", |form| {
        [prelude::paragraph(format!(
            "书目 {}",
            form.text("query").unwrap()
        ))]
    })
    .try_on_form_button(|_, form| match form.text("query") {
        Some("") => Err("请先输入书名".to_owned()),
        _ => Ok(Response::Message("已提交".to_owned())),
    });
    s.send(Intent::Panel).unwrap();
    assert!(!s.dialog().unwrap().body.contains("小岛"));
    s.send(Intent::Back).unwrap();
    s.send(Intent::on("start", Action::Activate)).unwrap();
    assert!(s.notice().error);
    assert_eq!(s.notice().text, "请先输入书名");
    assert!(s.progress().is_none() && !s.can_retry());
    s.send(Intent::on("query", Action::Set(Value::Text("小岛".into()))))
        .unwrap();
    assert!(!s.notice().error && !s.dirty() && !s.can_undo());
    s.send(Intent::Panel).unwrap();
    assert_eq!(s.dialog().unwrap().body, "书目 小岛");
    s.send(Intent::Back).unwrap();
    s.send(Intent::on("start", Action::Activate)).unwrap();
    assert_eq!(s.notice().text, "已提交");
    assert!(!s.notice().error);
    assert!(!s.document().fields.contains_key("query"));
}

#[cfg(feature = "components")]
#[test]
fn loading_a_document_drops_old_search_terms_but_failed_loads_preserve_them() {
    let mut s = Session::new(
        "books",
        "书目",
        vec![
            Field::text("query", "查找", "", 80).transient(),
            Field::choice("page", "页", "all", [("all", "全部"), ("mine", "收藏")]).transient(),
            Field::switch("wrap", "换行", true),
        ],
    )
    .unwrap();
    let original = s.document();
    let owner = s.token().clone();
    for (id, text) in [("query", "先前的查询"), ("page", "mine")] {
        s.send(Intent::on(id, Action::Set(Value::Text(text.into()))))
            .unwrap();
    }
    s.send(Intent::on("wrap", Action::Toggle)).unwrap();
    let mut bad = original.clone();
    bad.fields
        .insert("query".into(), Value::Text("传入查询".into()));
    assert!(s.load(bad).is_err());
    assert_eq!(s.token(), &owner);
    assert_eq!(s.form().text("query"), Some("先前的查询"));
    assert!(s.dirty());
    s.load(original.clone()).unwrap();
    assert_ne!(s.token(), &owner);
    assert_eq!(s.form().text("query"), Some(""));
    assert_eq!(s.form().text("page"), Some("all"));
    assert_eq!(s.document(), original);
    assert!(!s.dirty() && !s.can_undo());
}

#[test]
fn form_panel_tracks_focus_without_invalidating_value_only_panels() {
    use std::{cell::Cell, rc::Rc};
    for navigation in [false, true] {
        let count = Rc::new(Cell::new(0));
        let calls = count.clone();
        let mut s = if navigation {
            fixture().form_panel("焦点", move |form| {
                calls.set(calls.get() + 1);
                [prelude::paragraph(form.focus_id().unwrap())]
            })
        } else {
            fixture().panel("字段", move |_| {
                calls.set(calls.get() + 1);
                "缓存".to_owned()
            })
        };
        s.send(Intent::Panel).unwrap();
        s.send(Intent::Back).unwrap();
        s.send(Action::Next).unwrap();
        s.send(Intent::Panel).unwrap();
        if navigation {
            assert_eq!(s.dialog().unwrap().body, "language");
            assert_eq!(count.get(), 2);
        } else {
            assert_eq!(count.get(), 1);
        }
    }
}

#[cfg(feature = "components")]
#[test]
fn only_form_aware_commands_lose_retry_on_transient_selection_changes() {
    for reads_selection in [false, true] {
        let session = Session::new(
            "catalog",
            "书目",
            vec![
                Field::text("filter", "筛选", "甲", 10).transient(),
                Field::switch("wrap", "折行", true),
                Field::button("run", "检查"),
            ],
        )
        .unwrap();
        let mut s = if reads_selection {
            session.on_form_button(|_, form| {
                Response::task(form.text("filter").unwrap(), || {
                    Update::Failed("失败".into())
                })
            })
        } else {
            session
                .on_button(|_, _| Response::task("通用检查", || Update::Failed("失败".into())))
        };
        s.send(Intent::on("run", Action::Activate)).unwrap();
        let ticket = s.progress().unwrap().ticket;
        s.send(Intent::on("filter", Action::Set(Value::Text("乙".into()))))
            .unwrap();
        assert_eq!(s.progress().unwrap().ticket, ticket);
        s.advance(ticket).unwrap();
        assert_eq!(s.can_retry(), !reads_selection);
        assert_eq!(s.send(Intent::Retry).is_ok(), !reads_selection);
        s.send(Intent::on("run", Action::Focus)).unwrap();
        if reads_selection {
            s.send(Action::Activate).unwrap();
            assert_eq!(s.progress().unwrap().name, "乙");
        }
        s.send(Intent::on("filter", Action::Set(Value::Text("丙".into()))))
            .unwrap();
        s.send(Intent::on("wrap", Action::Toggle)).unwrap();
        assert!(s.progress().is_none());
        assert_eq!(s.can_retry(), !reads_selection);
        assert_eq!(s.notice().text.contains("可按新内容重试"), !reads_selection);
    }
}
