use cellweft_core::*;
fn fixture() -> Form {
    Form::new(vec![
        Field::stepper("margin", "边距", 2, 0, 4, "em").group("样式"),
        Field::switch("wrap", "换行", true),
        Field::text("author", "作者", "张三", 4),
        Field::choice("lang", "语言", "zh", [("zh", "中文"), ("fr", "法语")]),
        Field::button("run", "预览"),
        Field::text("locked", "版本", "v1", 3).read_only(),
        Field::switch("disabled", "高级", false).disabled(),
    ])
    .unwrap()
}
#[test]
fn no_empty_or_duplicate_identifiers() {
    assert_eq!(
        Form::new(vec![Field::button("", "x")]).unwrap_err(),
        Reject::InvalidField
    );
    assert_eq!(
        Form::new(vec![Field::button("x", " "),]).unwrap_err(),
        Reject::InvalidField
    );
    assert_eq!(
        Form::new(vec![Field::button("x", "a"), Field::button("x", "b")]).unwrap_err(),
        Reject::DuplicateId
    );
    assert_eq!(
        Form::new(vec![Field::choice("s", "s", "0", [("a", "a"), ("a", "b")])]).unwrap_err(),
        Reject::InvalidOptions
    );
    assert_eq!(
        Form::new(vec![Field::stepper("s", "s", 5, 0, 4, "")]).unwrap_err(),
        Reject::Limit
    );
}
#[test]
fn no_focus_and_order_changes() {
    let mut f = Form::new(vec![]).unwrap();
    assert!(f.current().is_none());
    assert_eq!(f.dispatch(Action::Next), Err(Reject::NoFocus));
    f.replace(fixture().fields().to_vec()).unwrap();
    f.send(Some("wrap"), Action::Focus).unwrap();
    let mut list = f.fields().to_vec();
    list.reverse();
    f.replace(list).unwrap();
    assert_eq!(f.focus_id(), Some("wrap"));
    f.remove("wrap").unwrap();
    assert_eq!(f.focus_id(), Some("margin"));
    f.set_disabled("margin", true).unwrap();
    assert_eq!(f.focus_id(), Some("author"));
    for id in ["author", "lang", "run", "locked"] {
        f.set_disabled(id, true).unwrap();
    }
    assert_eq!(f.focus_id(), None);
    f.set_disabled("lang", false).unwrap();
    assert_eq!(f.focus_id(), Some("lang"));
}
#[test]
fn rejected_edits_keep_focus_and_value() {
    let mut f = fixture();
    let start = f.values();
    for (target, action, error) in [
        ("none", Action::Increase, Reject::Missing),
        ("disabled", Action::Toggle, Reject::Disabled),
        (
            "locked",
            Action::Set(Value::Text("v2".into())),
            Reject::ReadOnly,
        ),
        (
            "lang",
            Action::Set(Value::Text("de".into())),
            Reject::InvalidOption,
        ),
        ("margin", Action::Toggle, Reject::Unsupported),
        ("margin", Action::Set(Value::Number(5)), Reject::Limit),
        ("wrap", Action::Set(Value::Number(1)), Reject::WrongType),
        (
            "author",
            Action::Set(Value::Text("12345".into())),
            Reject::TooLong,
        ),
        (
            "author",
            Action::Set(Value::Text("\u{1b}[A".into())),
            Reject::SingleLine,
        ),
    ] {
        assert_eq!(f.send(Some(target), action), Err(error));
        assert_eq!(f.focus_id(), Some("margin"));
        assert_eq!(f.values(), start);
    }
    f.dispatch(Action::Previous).unwrap();
    assert_eq!(f.focus_id(), Some("locked"));
    assert_eq!(f.send(Some("run"), Action::Activate), Ok(Change::Invoked));
}
#[test]
fn snapshots_and_transactional_restore() {
    let mut f = fixture();
    let mut saved = f.values();
    let json = serde_json::to_value(f.snapshot()).unwrap();
    assert_eq!(json["nodes"][0]["role"], "spinbutton");
    assert_eq!(json["nodes"][0]["control"]["max"], 4);
    assert_eq!(json["nodes"][5]["actions"], serde_json::json!(["focus"]));
    assert_eq!(json["nodes"][6]["actions"], serde_json::json!([]));
    saved.insert("author".into(), Value::Text("李四".into()));
    saved.insert("lang".into(), Value::Text("en".into()));
    assert_eq!(f.merge(&saved), Err(Reject::InvalidOption));
    assert_eq!(f.values()["author"], Value::Text("张三".into()));
    saved.insert("lang".into(), Value::Text("fr".into()));
    f.merge(&saved).unwrap();
    assert_eq!(f.values(), saved);
    assert_eq!(f.focus_id(), Some("margin"));
    f.send(Some("lang"), Action::Increase).unwrap();
    assert_eq!(f.current().unwrap().control.formatted(), "中文");
}
#[test]
fn every_advertised_operation_is_supported() {
    let base = fixture();
    for n in base.snapshot().nodes {
        for op in n.actions {
            let a = match op {
                Operation::Focus => Action::Focus,
                Operation::Toggle => Action::Toggle,
                Operation::Activate => Action::Activate,
                Operation::Increase => Action::Increase,
                Operation::Decrease => Action::Decrease,
                Operation::Set => Action::Set(n.field.control.value().unwrap()),
            };
            base.clone().send(Some(&n.field.id), a).unwrap();
        }
    }
}
