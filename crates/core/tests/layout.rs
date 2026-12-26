use cellweft_core::{Action, Field, Intent, Presentation, Reject, Session, Value, layout::*};

#[test]
fn page_has_exactly_one_field_order_and_nested_group_defaults() {
    let mut s = Session::page(
        "demo",
        "例子",
        stack([
            columns([
                section("左", [Field::slider("size", "字号", 16, 10, 24, "px")]),
                section(
                    "右",
                    [
                        Field::switch("toc", "目录", true).disabled(),
                        Field::text("name", "名称", "甲", 10),
                    ],
                ),
            ]),
            section(
                "其它",
                [
                    Field::segmented("align", "对齐", "c", [("c", "中"), ("l", "左")])
                        .group("覆盖"),
                ],
            ),
        ]),
    )
    .unwrap();
    assert_eq!(
        s.form()
            .fields()
            .iter()
            .map(|f| f.group.as_str())
            .collect::<Vec<_>>(),
        ["左", "右", "右", "覆盖"]
    );
    assert_eq!(
        s.form().current().unwrap().presentation,
        Some(Presentation::Slider)
    );
    s.send(Action::Next).unwrap();
    assert_eq!(s.form().focus_id(), Some("name"));
    s.send(Intent::on("align", Action::Increase)).unwrap();
    assert_eq!(s.document().fields["align"], Value::Text("l".into()));
    let snap = serde_json::to_value(s.screen(0)).unwrap();
    assert_eq!(
        snap["layout"]["children"][0]["children"][1]["children"][1]["index"],
        2
    );
    assert_eq!(snap["form"]["nodes"][3]["presentation"], "segments");
    assert!(
        serde_json::to_value(s.document())
            .unwrap()
            .get("layout")
            .is_none()
    );
}

#[test]
fn diagnostic_names_the_offending_field_and_group() {
    let err = Session::page(
        "bad",
        "测试",
        columns([
            section("第一组", [Field::switch("dup", "原项", true)]),
            section("第二组", [Field::switch("dup", "重复项", false)]),
        ]),
    )
    .err()
    .unwrap();
    assert_eq!(err.reason, Reject::DuplicateId);
    for name in ["第二组", "dup", "重复项"] {
        assert!(err.to_string().contains(name));
    }
    assert!(Session::page("bad", "测试", grid(0, 36, [Field::button("a", "测试")])).is_err());
    assert!(Session::page("bad", "测试", section("  ", [Field::button("a", "测试")])).is_err());
    assert!(Session::page("bad", "测试", stack(Vec::<Field>::new())).is_err());
    assert!(Session::page("bad", "测试", Field::slider("v", "值", 1, 1, 1, "字")).is_err());
}

#[test]
fn grid_wraps_without_fabricating_zero_or_extra_tracks() {
    assert_eq!(tracks(0, 2, 34, 3), 1);
    assert_eq!(tracks(69, 2, 34, 3), 1);
    assert_eq!(tracks(70, 2, 34, 3), 2);
    assert_eq!(tracks(106, 2, 34, 3), 3);
    assert_eq!(tracks(999, 2, 34, 3), 3);
}

#[test]
fn presentation_and_layout_can_change_without_a_storage_migration() {
    let a = Session::new(
        "app",
        "旧版",
        vec![
            Field::choice("align", "对齐", "l", [("l", "左"), ("c", "中")]),
            Field::stepper("n", "数量", 8, 1, 10, ""),
        ],
    )
    .unwrap();
    let b = Session::page(
        "app",
        "新版本",
        section(
            "显示",
            [
                Field::slider("n", "数量", 3, 1, 10, "项"),
                Field::segmented("align", "方向", "c", [("c", "居中"), ("l", "居左")]),
            ],
        ),
    )
    .unwrap();
    let mut b = b.brand("  书房\n阅读  ");
    assert_eq!(a.brand_name(), "CellWeft");
    assert_eq!(b.screen(0).brand, "书房 阅读");
    b.load(a.document()).unwrap();
    assert_eq!(a.document(), b.document());
    assert!(!b.dirty());
}
