#![cfg(not(target_arch = "wasm32"))]
use cellweft_core::{
    Action, Field, Intent, Response, Session, Update,
    grid::{Event, Metrics},
};
use cellweft_host::{Effect, Host};
use std::{cell::Cell, rc::Rc};

#[test]
fn worker_results_do_not_cross_hosts_and_refresh_the_open_panel() {
    let make = || {
        let cache = Rc::new(Cell::new("待查询"));
        let view = cache.clone();
        let session = Session::new("books", "书目", vec![Field::button("search", "检索")])
            .unwrap()
            .panel("结果", move |_| view.get().into())
            .on_button(|_, _| Response::task("查询", || Update::Progress(0)));
        let mut host = Host::open(session, None);
        assert_eq!(host.send(Action::Activate), Effect::Updated);
        (host, cache)
    };
    let (mut a, result) = make();
    let (mut b, _) = make();
    let token = a.session().task_token().unwrap();
    let (returned, payload) = std::thread::spawn(move || (token, "新书目"))
        .join()
        .unwrap();
    assert!(!returned.is_current(b.session()));
    assert_eq!(
        b.report(&returned, Update::Done("错误页面".into())),
        Effect::Rejected
    );
    assert!(b.session().progress().is_some());
    a.send(Intent::Panel);
    assert!(returned.is_current(a.session()));
    result.set(payload);
    assert_eq!(
        a.report(&returned, Update::Done("成功".into())),
        Effect::Updated
    );
    assert_eq!(a.session().dialog().unwrap().body, payload);
    assert!(!returned.is_current(a.session()));
    assert_eq!(
        a.report(&returned, Update::Failed("迟到".into())),
        Effect::Rejected
    );
    assert_eq!(a.session().notice().text, "成功");
    let view = Metrics::pointer(80, 24);
    let version = a.render(view, 0).version;
    result.set("外部刷新");
    a.refresh_view();
    assert_eq!(a.session().dialog().unwrap().body, "外部刷新");
    assert_eq!(a.event(Event::new(version, "back")), Effect::Rejected);
    assert!(!a.session().dirty());
}

#[test]
fn host_queue_tokens_follow_their_owner_and_cannot_cancel_successors() {
    let app = || {
        Host::open(
            Session::new("book", "书架", vec![Field::button("add", "加入")]).unwrap(),
            None,
        )
    };
    let mut main = app();
    let mut other = app();
    let plan = || cellweft_core::Background::new("生成", || Update::Progress(10));
    let a = main.enqueue(plan()).unwrap();
    let b = main.enqueue(plan()).unwrap();
    let _c = other.enqueue(plan()).unwrap();
    assert!(other.cancel(&a).is_err());
    assert_eq!(
        main.report(&b, Update::Done("early".into())),
        Effect::Rejected
    );
    main.cancel(&a).unwrap();
    assert!(main.cancel(&a).is_err());
    assert!(b.is_current(main.session()));
    assert_eq!(main.report(&b, Update::Done("ok".into())), Effect::Updated);
    assert_eq!(main.session().task_records().len(), 2);
}
