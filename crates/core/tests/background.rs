use cellweft_core::{
    DialogKind, Signal,
    grid::{Event, Metrics, Surface},
    prelude::*,
};
use std::{cell::Cell, rc::Rc};
fn session() -> Session {
    Session::new(
        "work",
        "任务",
        vec![
            Field::text("name", "名称", "A", 32),
            Field::button("add", "加入"),
            Field::button("plain", "其他操作"),
        ],
    )
    .unwrap()
    .on_button(|id, v| {
        if id == "add" {
            let Value::Text(name) = v["name"].clone() else {
                unreachable!()
            };
            Response::background(name.clone(), move || Update::Done(name.clone()))
        } else {
            Response::Message("仍可操作".into())
        }
    })
}
fn task(name: &str, log: &Rc<Cell<u32>>) -> Background {
    let log = log.clone();
    Background::new(name, || Update::Progress(30)).on_cancel(move || log.set(log.get() + 1))
}
fn activate(s: &mut Session, id: &str) {
    s.send(Intent::on(id, Action::Activate)).unwrap();
}
#[test]
fn independent_plans_capture_values_and_advance_only_the_head() {
    let mut s = session();
    activate(&mut s, "add");
    let old = s.task_token().unwrap();
    s.send(Intent::on("name", Action::Set(Value::Text("B".into()))))
        .unwrap();
    activate(&mut s, "add");
    activate(&mut s, "plain");
    assert_eq!(s.notice().text, "仍可操作");
    assert_eq!(
        s.tasks().map(|j| j.name.as_str()).collect::<Vec<_>>(),
        ["A", "B"]
    );
    assert!(old.is_current(&s));
    let second = s.tasks().nth(1).unwrap().ticket;
    assert_eq!(s.advance(second), Err(Reject::Stale));
    s.send(Intent::Undo).unwrap();
    assert_eq!(s.queued(), 1);
    s.advance(old.ticket()).unwrap();
    assert_eq!(s.task_records()[0].message, "A");
    assert_eq!(s.progress().unwrap().ticket, second);
    assert_eq!(
        old.report(&mut s, Update::Done("late".into())),
        Err(Reject::Stale)
    );
    assert_eq!(s.cancel(&old), Err(Reject::Stale));
    s.advance(second).unwrap();
    assert!(s.progress().is_none());
    assert_eq!(s.task_records()[0].message, "B");
    assert_eq!(s.task_records()[0].task.percent, 100);
    assert_eq!(s.task_records().len(), 2);
    assert!(!s.dirty());
}
#[test]
fn queued_cancellation_is_targeted_and_reports_are_scoped() {
    let calls = Rc::new(Cell::new(0));
    let mut s = session().task_limits(3, 2);
    let a = s.enqueue(task("a", &calls)).unwrap();
    let b = s.enqueue(task("b", &calls)).unwrap();
    let c = s.enqueue(task("c", &calls)).unwrap();
    assert_eq!(s.enqueue(task("overflow", &calls)), Err(Reject::Busy));
    assert!(!b.is_current(&s));
    assert_eq!(b.report(&mut s, Update::Progress(80)), Err(Reject::Stale));
    let mut foreign = session();
    let wrong = foreign
        .enqueue(Background::new("other", || Update::Progress(0)))
        .unwrap();
    assert_eq!(s.cancel(&wrong), Err(Reject::Stale));
    s.cancel(&b).unwrap();
    assert_eq!(calls.get(), 1);
    assert_eq!(s.queued(), 1);
    assert_eq!(s.task_records()[0].outcome, Outcome::Cancelled);
    a.report(&mut s, Update::Failed("失败".into())).unwrap();
    assert_eq!(calls.get(), 1);
    assert!(c.is_current(&s) && !s.can_retry());
    assert_eq!(s.task_records()[0].outcome, Outcome::Failed);
    s.cancel(&c).unwrap();
    assert_eq!(calls.get(), 2);
    assert_eq!(s.task_records().len(), 2);
    assert_eq!(s.task_records()[1].task.name, "a");
    drop(s);
    assert_eq!(calls.get(), 2);
}
#[test]
fn late_cancel_gesture_cannot_cancel_the_next_ticket_even_inside_a_dialog() {
    let mut s = session();
    activate(&mut s, "add");
    activate(&mut s, "add");
    let first = s.task_token().unwrap();
    let mut ui = Surface::default();
    let m = Metrics::touch(38, 25);
    let scene = ui.render(&s, m, 0);
    assert_eq!(scene.queued, 1);
    assert!(!scene.region("field:plain").unwrap().disabled);
    let stale = Event::new(scene.version, "stop");
    let jobs = Event::new(scene.version, "tasks");
    ui.dispatch(&mut s, jobs).unwrap();
    assert_eq!(s.dialog().unwrap().kind, DialogKind::Tasks);
    let pick = Event::new(ui.render(&s, m, 0).version, "pick:0");
    first.report(&mut s, Update::Done("A".into())).unwrap();
    assert_eq!(s.dialog().unwrap().index, 0);
    assert_eq!(ui.dispatch(&mut s, pick), Err(Reject::Stale));
    assert_eq!(ui.dispatch(&mut s, stale), Err(Reject::Stale));
    assert_eq!(s.tasks().count(), 1);
    s.send(Intent::Pick { index: 1 }).unwrap();
    assert_eq!(s.dialog().unwrap().kind, DialogKind::Records);
    assert!(s.dialog().unwrap().body.contains("已完成"));
    s.send(Intent::Back).unwrap();
    assert_eq!(s.dialog().unwrap().kind, DialogKind::Tasks);
    s.send(Intent::Back).unwrap();
    assert!(s.dialog().is_none());
    assert_eq!(s.tasks().count(), 1);
}
#[test]
fn successful_load_discard_shutdown_and_drop_cancel_workers_exactly_once() {
    for mode in 0..4 {
        let calls = Rc::new(Cell::new(0));
        let mut s = session();
        let doc = s.document();
        let t = s.enqueue(task("one", &calls)).unwrap();
        s.enqueue(task("two", &calls)).unwrap();
        let mut bad = doc.clone();
        bad.application = "other".into();
        assert!(s.load(bad).is_err());
        assert_eq!(calls.get(), 0);
        match mode {
            0 => s.load(doc).unwrap(),
            1 | 2 => {
                s.send(if mode == 1 {
                    Intent::Discard
                } else {
                    Intent::Quit
                })
                .unwrap();
                assert_eq!(calls.get(), 0);
                let signal = s.send(Intent::Pick { index: 1 }).unwrap();
                assert_eq!(signal == Signal::Exit, mode == 2);
            }
            _ => {}
        }
        if mode < 3 {
            assert!(!t.is_current(&s));
            assert!(s.tasks().next().is_none());
        }
        drop(s);
        assert_eq!(calls.get(), 2)
    }
}
#[test]
fn malformed_progress_fails_one_producer_not_the_queue_and_history_can_be_disabled() {
    let mut s = session().task_limits(2, 0);
    let t = s
        .enqueue(Background::new("bad", || Update::Progress(101)))
        .unwrap();
    activate(&mut s, "add");
    s.advance(t.ticket()).unwrap();
    assert_eq!(s.progress().unwrap().name, "A");
    assert!(s.notice().error);
    assert!(s.task_records().is_empty());
    s.send(Intent::CancelTask).unwrap();
    assert!(!s.has_task_center());
}
#[test]
fn legacy_task_still_blocks_submissions_and_retries_only_its_own_draft() {
    let mut s = session().on_button(|_, _| Response::task("edit", || Update::Progress(40)));
    activate(&mut s, "add");
    assert_eq!(
        s.send(Intent::on("plain", Action::Activate)),
        Err(Reject::Busy)
    );
    assert_eq!(
        s.enqueue(Background::new("bg", || Update::Progress(1))),
        Err(Reject::Busy)
    );
    s.send(Intent::on("name", Action::Set(Value::Text("new".into()))))
        .unwrap();
    assert!(s.can_retry() && s.progress().is_none());
    assert!(s.task_records().is_empty());
}
#[cfg(feature = "components")]
#[test]
fn navigation_does_not_change_worker_identity_or_overwrite_editor_input() {
    let mut s = Session::pages(
        "nav",
        [
            Page::new("a", "首页", link("next", "另一页", "b")),
            Page::new("b", "详情", Field::text("input", "名称", "", 20)),
        ],
    )
    .unwrap();
    let token = s
        .enqueue(Background::new("one", || Update::Progress(4)))
        .unwrap();
    activate(&mut s, "next");
    let mut ui = Surface::default();
    let m = Metrics::pointer(50, 24);
    let event = Event::new(ui.render(&s, m, 0).version, "field:input");
    ui.dispatch(&mut s, event).unwrap();
    assert_eq!(ui.render(&s, m, 0).scope, "edit");
    token.report(&mut s, Update::Done("done".into())).unwrap();
    let scene = ui.render(&s, m, 0);
    assert_eq!(scene.scope, "edit");
    let mut send = Event::new(scene.version, "commit");
    send.text = Some("未中断".into());
    ui.dispatch(&mut s, send).unwrap();
    assert_eq!(s.form().text("input"), Some("未中断"));
}

#[test]
fn duplicate_keys_are_opt_in_and_expire_at_the_terminal_event() {
    let mut s = session();
    let make = || Background::new("name", || Update::Done("ok".into())).key("secret");
    let a = s.enqueue(make()).unwrap();
    assert!(s.pending("secret"));
    assert_eq!(s.task_key(a.ticket()), Some("secret"));
    assert_eq!(s.enqueue(make()), Err(Reject::Busy));
    assert_eq!(
        s.enqueue(Background::new("test", || Update::Progress(0)).key("")),
        Err(Reject::InvalidField)
    );
    let scene = Surface::default()
        .render(&s, Metrics::touch(35, 20), 0)
        .task
        .clone();
    assert!(!serde_json::to_string(&scene).unwrap().contains("secret"));
    s.advance(a.ticket()).unwrap();
    assert_eq!(s.task_key(a.ticket()), None);
    assert!(
        !serde_json::to_string(s.task_records())
            .unwrap()
            .contains("secret")
    );
    let b = s.enqueue(make()).unwrap();
    assert_ne!(a, b);
    s.cancel(&b).unwrap();
    assert!(!s.pending("secret"));
    s.enqueue(make()).unwrap();
}
#[test]
fn inspecting_a_waiting_task_is_safe_and_back_follows_its_ticket() {
    let mut s = session();
    let calls = Rc::new(Cell::new(0));
    let a = s.enqueue(task("A", &calls)).unwrap();
    let b = s.enqueue(task("B", &calls)).unwrap();
    let c = s.enqueue(task("C", &calls)).unwrap();
    s.send(Intent::Tasks).unwrap();
    s.send(Intent::Pick { index: 1 }).unwrap();
    assert_eq!(s.dialog().unwrap().kind, DialogKind::Task);
    assert!(s.dialog().unwrap().body.contains("等待中"));
    assert_eq!(calls.get(), 0);
    s.send(Action::Activate).unwrap();
    assert_eq!(s.dialog().unwrap().index, 1);
    assert_eq!(s.tasks().count(), 3);
    s.send(Action::Activate).unwrap();
    s.send(Action::Next).unwrap();
    assert_eq!(s.dialog().unwrap().index, 1);
    a.report(&mut s, Update::Done("done".into())).unwrap();
    assert!(b.is_current(&s));
    assert_eq!(s.dialog().unwrap().index, 0);
    b.report(&mut s, Update::Progress(61)).unwrap();
    assert!(s.dialog().unwrap().body.contains("61%"));
    s.send(Intent::Back).unwrap();
    assert_eq!(s.dialog().unwrap().index, 0);
    s.send(Intent::Pick { index: 1 }).unwrap();
    s.send(Intent::Pick { index: 1 }).unwrap();
    assert_eq!(s.dialog().unwrap().kind, DialogKind::Tasks);
    assert_eq!(s.task_records()[0].task.ticket, c.ticket());
    assert_eq!(calls.get(), 1);
    s.send(Intent::Pick { index: 0 }).unwrap();
    s.send(Action::Next).unwrap();
    b.report(&mut s, Update::Done("done".into())).unwrap();
    assert_eq!(s.dialog().unwrap().kind, DialogKind::Records);
    assert_eq!(s.dialog().unwrap().index, 0);
    s.send(Intent::Back).unwrap();
    assert!(s.dialog().is_none());
    assert_eq!(
        s.send(Intent::InspectTask { ticket: b.ticket() }),
        Err(Reject::Stale)
    );
}

#[test]
fn background_updates_leave_foreground_errors_and_report_details_intact() {
    let mut s = session();
    activate(&mut s, "add");
    activate(&mut s, "add");
    s.notify("章节起点应小于终点", true);
    let original = s.notice().serial;
    let first = s.task_token().unwrap();
    first.report(&mut s, Update::Progress(52)).unwrap();
    assert_eq!(s.notice().serial, original);
    first
        .report(&mut s, Update::Failed("A 连接失败".into()))
        .unwrap();
    let second = s.task_token().unwrap();
    second.report(&mut s, Update::Done("ok".into())).unwrap();
    assert_eq!(s.notice().serial, original);
    assert_eq!(s.task_records().len(), 2);
    s.send(Intent::TaskHistory).unwrap();
    assert!(s.dialog().unwrap().body.contains("A 连接失败"));
}

#[test]
fn a_failed_worker_never_invalidates_unrelated_input() {
    let mut s = session();
    activate(&mut s, "add");
    let active = s.task_token().unwrap();
    let mut surface = Surface::default();
    let m = Metrics::touch(38, 25);
    let edit = Event::new(surface.render(&s, m, 0).version, "field:name");
    surface.dispatch(&mut s, edit).unwrap();
    assert_eq!(surface.render(&s, m, 0).scope, "edit");
    active
        .report(&mut s, Update::Failed("导出失败".into()))
        .unwrap();
    let scene = surface.render(&s, m, 0);
    assert_eq!(scene.scope, "edit");
    assert!(scene.notice.error);
    assert!(!scene.region("edit").unwrap().invalid);
    let mut submit = Event::new(scene.version, "commit");
    submit.text = Some("n".repeat(33));
    assert!(surface.dispatch(&mut s, submit).is_err());
    assert!(surface.render(&s, m, 0).region("edit").unwrap().invalid);
}

#[test]
fn confirming_shutdown_explains_waiting_work_and_resets_after_a_completion() {
    let mut s = session();
    for _ in 0..3 {
        activate(&mut s, "add");
    }
    let first = s.task_token().unwrap();
    s.send(Intent::Quit).unwrap();
    let dialog = s.dialog().unwrap();
    assert_eq!(dialog.items[0].label, "保留任务");
    assert!(dialog.body.contains("等待中的 2 项"));
    s.send(Action::Next).unwrap();
    assert_eq!(s.dialog().unwrap().index, 1);
    first.report(&mut s, Update::Done("done".into())).unwrap();
    assert_eq!(s.dialog().unwrap().index, 0);
    assert!(s.dialog().unwrap().body.contains("等待中的 1 项"));
    s.send(Action::Activate).unwrap();
    assert!(s.dialog().is_none());
    assert_eq!(s.tasks().count(), 2);
}
