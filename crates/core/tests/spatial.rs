use cellweft_core::{
    Action, Field, Intent, Reject, Session, Signal, Value,
    grid::{Event, Metrics, Surface},
    layout::*,
};

fn buttons(ids: &[&str]) -> Block {
    grid(ids.len(), 16, ids.iter().map(|id| Field::button(id, id)))
}

fn go(surface: &mut Surface, session: &mut Session, m: Metrics, key: &str, focus: &str) {
    let version = surface.render(session, m, 0).version;
    let signal = surface.dispatch(session, Event::new(version, key)).unwrap();
    assert_eq!(signal, Signal::None);
    assert_eq!(session.form().focus_id(), Some(focus), "{key} at {m:?}");
    assert!(!session.notice().error, "{}", session.notice().text);
}

#[test]
fn move_across_a_row_and_keep_the_column_through_a_spanning_button() {
    for m in [Metrics::pointer(104, 12), Metrics::touch(104, 16)] {
        let mut s = Session::page(
            "a",
            "导航",
            stack([
                buttons(&["a", "b", "c", "d"]),
                Field::button("full", "跨列").into(),
                buttons(&["e", "f", "g", "h"]),
            ]),
        )
        .unwrap()
        .spatial_navigation();
        let mut host = Surface::default();
        let original = s.document();
        let notice = s.notice().serial;
        for (key, focus) in [
            ("key:left", "a"),
            ("key:up", "a"),
            ("key:right", "b"),
            ("key:right", "c"),
            ("key:down", "full"),
            ("key:down", "g"),
            ("key:right", "h"),
            ("key:right", "h"),
            ("key:down", "h"),
            ("key:up", "full"),
            ("key:up", "d"),
            ("key:left", "c"),
            ("key:down", "full"),
        ] {
            go(&mut host, &mut s, m, key, focus);
        }
        assert_eq!(s.document(), original);
        assert_eq!(s.notice().serial, notice);
        // Another viewport has no sticky column, even for the same session.
        go(&mut Surface::default(), &mut s, m, "key:down", "e");
        // Resizing to one column must discard the previous horizontal map.
        let narrow = Metrics::touch(30, 10);
        go(&mut host, &mut s, narrow, "key:right", "e");
        go(&mut host, &mut s, narrow, "key:down", "f");
        go(&mut host, &mut s, narrow, "key:up", "e");
    }
}

#[test]
fn screen_order_is_distinct_from_tab_order_and_skips_disabled_fields() {
    let mut s = Session::page(
        "a",
        "分栏",
        split(
            stack([Field::button("a", "先"), Field::button("b", "后")]),
            stack([Field::button("c", "右"), Field::button("d", "下")]),
        ),
    )
    .unwrap()
    .spatial_navigation();
    let m = Metrics::pointer(108, 30);
    let mut host = Surface::default();
    go(&mut host, &mut s, m, "key:right", "c");
    go(&mut host, &mut s, m, "key:down", "d");
    go(&mut host, &mut s, m, "key:left", "b");
    s.send(Action::Next).unwrap();
    assert_eq!(s.form().focus_id(), Some("c"));
    let mut s = Session::page(
        "b",
        "跳过",
        grid(
            3,
            16,
            [
                Field::button("first", "第一个"),
                Field::button("off", "禁用").disabled(),
                Field::button("last:id", "最后一个"),
            ],
        ),
    )
    .unwrap()
    .spatial_navigation();
    go(&mut host, &mut s, m, "key:right", "last:id");
    go(&mut host, &mut s, m, "key:left", "first");
}

#[test]
fn workspace_group_shortcuts_are_not_duplicate_stops_in_the_form() {
    let mut s = Session::page(
        "a",
        "工作台",
        stack([
            section("常用", [buttons(&["books", "prefs"])]),
            section("进阶", [buttons(&["files", "other"])]),
        ]),
    )
    .unwrap()
    .with_layout(workspace().navigation(22))
    .spatial_navigation();
    let m = Metrics::pointer(170, 40);
    let mut host = Surface::default();
    let frame = host.render(&s, m, 0);
    assert!(frame.region("nav:books").is_some());
    go(&mut host, &mut s, m, "key:right", "prefs");
    go(&mut host, &mut s, m, "key:down", "other");
    go(&mut host, &mut s, m, "key:left", "files");
    go(&mut host, &mut s, m, "key:up", "books");
}

#[test]
fn adjustments_do_not_escape_a_composite_or_an_open_picker() {
    let mut s = Session::page(
        "a",
        "调值",
        stack([
            grid(
                2,
                20,
                [
                    Field::text("query", "请输入", "", 20),
                    Field::button("search", "查找"),
                ],
            ),
            grid(
                2,
                20,
                [
                    Field::slider("n", "大小", 6, 1, 9, "px"),
                    Field::segmented("mode", "格式", "a", [("a", "A"), ("b", "B")]),
                ],
            ),
            grid(
                2,
                20,
                [
                    Field::switch("enabled", "开关", true),
                    Field::button("save", "保存"),
                ],
            ),
        ]),
    )
    .unwrap()
    .spatial_navigation();
    let m = Metrics::pointer(132, 32);
    let mut host = Surface::default();
    for (key, focus) in [
        ("key:right", "search"),
        ("key:down", "mode"),
        ("key:left", "mode"),
        ("key:down", "save"),
        ("key:left", "enabled"),
        ("key:left", "enabled"),
        ("key:up", "n"),
        ("key:right", "n"),
        ("key:up", "query"),
    ] {
        go(&mut host, &mut s, m, key, focus);
    }
    assert_eq!(s.form().values()["n"], Value::Number(7));
    assert_eq!(s.form().values()["enabled"], Value::Flag(false));
    assert_eq!(s.form().values()["mode"], Value::Text("b".into()));
    s.send(Intent::on("mode", Action::Activate)).unwrap();
    let index = s.dialog().unwrap().index;
    go(&mut host, &mut s, m, "key:left", "mode");
    assert_eq!(s.dialog().unwrap().index, index);
    go(&mut host, &mut s, m, "key:up", "mode");
    assert_ne!(s.dialog().unwrap().index, index);
    go(&mut host, &mut s, m, "key:back", "mode");
    assert_eq!(s.form().values()["mode"], Value::Text("b".into()));
}

#[test]
fn stale_frames_cannot_redirect_focus_and_legacy_forms_keep_their_order() {
    let m = Metrics::pointer(100, 20);
    let mut host = Surface::default();
    let mut s = Session::page("a", "默认", buttons(&["a", "b"])).unwrap();
    go(&mut host, &mut s, m, "key:down", "b");
    let mut s = s.spatial_navigation();
    let old = host.render(&s, m, 0).version;
    host.render(&s, Metrics::touch(28, 28), 0);
    assert_eq!(
        host.dispatch(&mut s, Event::new(old, "key:left")),
        Err(Reject::Stale)
    );
    assert_eq!(s.form().focus_id(), Some("b"));
}

#[cfg(feature = "components")]
#[test]
fn disclosures_use_arrows_only_when_standalone_and_hidden_rows_disappear() {
    use cellweft_core::Presentation;
    let toggle = |id: &str| {
        let mut field = Field::switch(id, id, false).transient();
        field.presentation = Some(Presentation::Disclosure);
        field
    };
    let mut s = Session::page(
        "a",
        "详情",
        stack([
            disclosure("options", "调整范围", Field::button("all", "全书")),
            grid(2, 16, [toggle("intro"), toggle("meta")]),
        ]),
    )
    .unwrap()
    .spatial_navigation();
    let mut host = Surface::default();
    for (key, focus) in [
        ("key:right", "options"),
        ("key:down", "all"),
        ("key:up", "options"),
        ("key:left", "options"),
        ("key:down", "intro"),
        ("key:right", "meta"),
        ("key:right", "meta"),
        ("key:left", "intro"),
        ("key:left", "intro"),
    ] {
        go(&mut host, &mut s, Metrics::pointer(90, 20), key, focus);
    }
    for id in ["intro", "meta", "options"] {
        assert_eq!(s.form().get(id).unwrap().expanded(), Some(false));
    }
    assert!(!s.form().visible("all"));
}
