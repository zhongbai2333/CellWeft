#![cfg(feature = "components")]
use cellweft_core::{
    Form, Intent, Signal,
    grid::{Event, Metrics, Surface},
    prelude::*,
};

struct Custom;
impl Widget for Custom {
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        let half = ctx.width / 2;
        let a = Cells::new(0, 0, half, p.height());
        let b = Cells::new(half, 0, half, p.height());
        let act = |id: &str| Target::new(id, "一半", Action::Command(id.into()));
        p.fill(Cells::new(0, 0, u16::MAX, usize::MAX), 0xffabcd01);
        p.text(u16::MAX, usize::MAX, "outside", Tone::Warning);
        p.text(0, 0, "👨‍👦中文星河 abcdefg", Tone::Positive);
        assert!(!p.target(Cells::new(1, 0, p.width(), 12), act("spill")));
        assert!(p.target(a, act("a")));
        assert!(!p.target(b, act("a")));
        assert!(!p.target(a, act("other")));
        assert!(p.target(b, act("b").current(true)));
    }
    fn input(
        &self,
        _: &Form,
        _: &Field,
        action: Action,
        state: &mut State,
    ) -> Result<Action, Reject> {
        state.insert("seen".into(), "1".into());
        match action {
            Action::Command(s) if s == "a" => Ok(Action::Set(Value::Number(123))),
            Action::Command(s) if s == "b" => Ok(Action::Toggle),
            _ => Err(Reject::Unsupported),
        }
    }
    fn describe(&self, _: &Session, _: Option<&Field>, s: &State) -> String {
        s.get("seen").cloned().unwrap_or_default()
    }
}

#[test]
fn extension_hits_are_scoped_and_failed_inputs_are_atomic() {
    let mut s = Session::page(
        "unit",
        "扩展",
        control(Field::switch("a", "开关", false), Custom),
    )
    .unwrap();
    let mut surface = Surface::default();
    let m = Metrics::touch(12, 9);
    let d = surface.render(&s, m, 0);
    assert_eq!(d.focus, "widget:a:b");
    assert!(
        d.ink
            .iter()
            .all(|i| i.rect.right() <= d.cols && i.rect.end() <= d.rows && i.color <= 0xffffff)
    );
    let v = d.version;
    assert_eq!(
        surface.dispatch(&mut s, Event::new(v, "widget:a:a")),
        Err(Reject::WrongType)
    );
    assert_eq!(s.description_of("a").as_deref(), Some(""));
    assert!(!s.dirty());
    assert_eq!(
        surface.dispatch(&mut s, Event::new(v, "widget:a:b")),
        Err(Reject::Stale)
    );
    let v = surface.render(&s, m, 0).version;
    assert_eq!(
        surface.dispatch(&mut s, Event::new(v, "widget:a:b")),
        Ok(Signal::None)
    );
    assert_eq!(s.description_of("a").as_deref(), Some("1"));
    assert!(s.dirty());
    s.send(Intent::Undo).unwrap();
    assert!(!s.dirty());
    s.load(s.document()).unwrap();
    assert_eq!(s.description_of("a").as_deref(), Some(""));
}

#[test]
fn conditional_sections_leave_navigation_and_transcripts_without_losing_saved_data() {
    let mut s = Session::page(
        "unit",
        "条件",
        stack([
            Block::from(Field::switch("show", "显示", false)),
            when(
                "show",
                Value::Flag(true),
                Field::switch("visible", "正文", false),
            ),
            when(
                "visible",
                Value::Flag(true),
                Field::text("detail", "详情", "", 7),
            ),
            Field::button("end", "完成").into(),
        ]),
    )
    .unwrap();
    assert_eq!(s.screen(0).form.nodes.len(), 2);
    s.send(Action::Next).unwrap();
    assert_eq!(s.form().focus_id(), Some("end"));
    assert_eq!(
        s.send(Intent::on("visible", Action::Toggle)),
        Err(Reject::Blocked)
    );
    for id in ["show", "visible"] {
        s.send(Intent::on(id, Action::Toggle)).unwrap();
    }
    let doc = s.document();
    s.send(Intent::on(
        "detail",
        Action::Set(Value::Text("看见".into())),
    ))
    .unwrap();
    s.send(Intent::on("show", Action::Toggle)).unwrap();
    assert!(!s.form().visible("detail"));
    assert_eq!(s.document().fields["detail"], Value::Text("看见".into()));
    s.send(Intent::Palette).unwrap();
    assert!(
        !s.dialog()
            .unwrap()
            .items
            .iter()
            .any(|entry| entry.label == "详情")
    );
    s.send(Intent::Back).unwrap();
    s.send(Intent::Undo).unwrap();
    assert!(s.form().visible("detail"));
    s.load(doc).unwrap();
    assert!(s.form().visible("detail"));
    assert!(
        Session::page(
            "a",
            "a",
            when("missing", Value::Number(1), Field::button("test", "测试"))
        )
        .is_err()
    );
}

#[cfg(feature = "widgets")]
#[test]
fn million_items_only_query_the_visible_page() {
    use std::{cell::Cell, rc::Rc};
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    let mut s = Session::page(
        "big",
        "大列表",
        virtual_list("all", "所有条目", 1, 1_000_000, move |i| {
            counter.set(counter.get() + 1);
            format!("第 {} 项", i + 1)
        })
        .rows(7),
    )
    .unwrap();
    let mut ui = Surface::default();
    let m = Metrics::touch(42, 36);
    let scene = ui.render(&s, m, 0);
    assert_eq!(calls.get(), 7);
    assert_eq!(
        scene
            .nodes
            .iter()
            .filter(|n| n.id.starts_with("widget:"))
            .count(),
        9
    );
    let v = scene.version;
    ui.dispatch(&mut s, Event::new(v, "widget:all:next"))
        .unwrap();
    assert_eq!(s.document().fields["all"], Value::Number(8));
    s.send(Action::Set(Value::Number(1_000_000))).unwrap();
    let end = ui.render(&s, m, 0);
    assert_eq!(end.focus, "widget:all:row999999");
    assert!(end.region("widget:all:next").unwrap().disabled);
    assert_eq!(calls.get(), 8);
    assert_eq!(s.send(Action::Increase), Err(Reject::Limit));
    assert!(!s.screen(0).form.nodes.is_empty());
    assert_eq!(calls.get(), 8);
}

#[cfg(feature = "widgets")]
#[test]
fn tree_collapses_keep_the_selected_item_reachable() {
    let mut s = Session::page(
        "tree",
        "目录",
        tree(
            "ch",
            "章节",
            "a",
            [
                Branch::new("a", "上卷")
                    .children([Branch::new("a1", "上篇"), Branch::new("a2", "下篇")]),
                Branch::new("b", "下卷"),
            ],
        ),
    )
    .unwrap();
    s.send(Action::Activate).unwrap();
    assert!(!s.dirty());
    s.send(Action::Increase).unwrap();
    assert_eq!(s.document().fields["ch"], Value::Text("b".into()));
    s.send(Action::Activate).unwrap();
    s.send(Intent::Filter {
        query: "下篇".into(),
    })
    .unwrap();
    s.send(Action::Activate).unwrap();
    let mut ui = Surface::default();
    assert_eq!(
        ui.render(&s, Metrics::pointer(100, 30), 0).focus,
        "widget:ch:row-a2"
    );
    assert_eq!(
        s.send(Action::Command("9999999999".into())),
        Err(Reject::Unsupported)
    );
}

#[cfg(feature = "widgets")]
#[test]
fn transient_tabs_are_not_edits_and_history_reveals_the_correct_panel() {
    let mut s = Session::page(
        "tabs",
        "面板",
        tab_view(
            "tab",
            "标签",
            "home",
            [
                (
                    "home",
                    "首页",
                    Block::from(Field::switch("pin", "置顶", false)),
                ),
                (
                    "text",
                    "编辑",
                    accordion(
                        "details",
                        "更多",
                        false,
                        Field::multiline("note", "正文", "", 50),
                    ),
                ),
            ],
        ),
    )
    .unwrap()
    .validate_with(|v| {
        if v["note"] == Value::Text("bad".into()) {
            Errors::from([("note".to_owned(), "请修订".to_owned())])
        } else {
            Errors::new()
        }
    });
    let initial = s.document();
    assert_eq!(s.form().position(), (1, 2));
    assert_eq!(initial.fields.len(), 2);
    let change = |s: &mut Session, key: &str| {
        s.send(Intent::on("tab", Action::Set(Value::Text(key.into()))))
            .unwrap();
    };
    change(&mut s, "text");
    s.send(Intent::on("details", Action::Toggle)).unwrap();
    assert_eq!(s.form().position(), (2, 3));
    assert_eq!(s.document(), initial);
    assert!(!s.can_undo() && !s.dirty());
    s.send(Intent::on("note", Action::Set(Value::Text("bad".into()))))
        .unwrap();
    s.send(Intent::on("details", Action::Toggle)).unwrap();
    change(&mut s, "home");
    assert_eq!(s.send(Intent::Save), Ok(Signal::None));
    assert!(s.notice().error);
    assert_eq!(s.form().text("tab"), Some("text"));
    assert_eq!(s.form().flag("details"), Some(true));
    assert_eq!(s.form().focus_id(), Some("note"));
    change(&mut s, "home");
    s.send(Intent::Undo).unwrap();
    assert_eq!(s.form().focus_id(), Some("note"));
    assert_eq!(s.document(), initial);
    change(&mut s, "home");
    s.send(Intent::Redo).unwrap();
    assert_eq!(s.form().text("note"), Some("bad"));
    let mut crafted = initial;
    crafted
        .fields
        .insert("tab".into(), Value::Text("home".into()));
    assert!(s.load(crafted).is_err());
    assert_eq!(s.form().text("tab"), Some("text"));
}

#[cfg(feature = "widgets")]
#[test]
fn table_keeps_narrow_columns_searchable_and_rejects_broken_rows() {
    let broken = table("t", "表格", "a", ["A", "B"], [Row::new("a", ["one"])]);
    assert!(Session::page("bad", "错误", broken).is_err());
    let table = table(
        "t",
        "表格",
        "a",
        ["编号", "名字", "地点"],
        [
            Row::new("a", ["01", "甲", "森林"]),
            Row::new("b", ["02", "乙", "沙漠"]),
        ],
    );
    let mut s = Session::page("ok", "表格", table).unwrap();
    let mut grid = Surface::default();
    let d = grid.render(&s, Metrics::touch(20, 14), 0);
    let row = d.region("widget:t:row-b").unwrap();
    assert!(row.label.contains("地点 沙漠"));
    let v = d.version;
    grid.dispatch(&mut s, Event::new(v, "widget:t:row-a"))
        .unwrap();
    s.send(Intent::Filter {
        query: "沙漠".into(),
    })
    .unwrap();
    s.send(Action::Activate).unwrap();
    assert_eq!(s.form().text("t"), Some("b"));
}

#[cfg(feature = "widgets")]
#[test]
fn adaptive_split_follows_the_bound_ratio_but_stacks_below_minimum() {
    let layout = stack(blocks![
        Field::slider("ratio", "占比", 25, 10, 90, "%"),
        split(
            Field::switch("a", "左", false),
            Field::switch("b", "右", false)
        )
        .minimums(20, 20)
        .ratio_from("ratio")
    ]);
    let mut s = Session::page("split", "分栏", layout)
        .unwrap()
        .with_layout(fluid());
    let mut ui = Surface::default();
    let rects = |ui: &mut Surface, s: &Session, m| {
        let d = ui.render(s, m, 0);
        (
            d.region("field:a").unwrap().rect,
            d.region("field:b").unwrap().rect,
        )
    };
    let wide = Metrics::pointer(200, 40);
    let (a, b) = rects(&mut ui, &s, wide);
    assert!(a.w < b.w && a.y == b.y);
    s.send(Action::Set(Value::Number(75))).unwrap();
    let (a, b) = rects(&mut ui, &s, wide);
    assert!(a.w > b.w && a.y == b.y);
    let (a, b) = rects(&mut ui, &s, Metrics::touch(32, 20));
    assert!(a.end() <= b.y);
}
