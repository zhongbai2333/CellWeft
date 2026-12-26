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
