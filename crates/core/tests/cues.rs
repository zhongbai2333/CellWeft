mod common;

use cellweft_core::{
    Intent,
    grid::{Event, Metrics, Scene, Surface},
    prelude::*,
};
use common::geometry;

// Inspect the actual painted cells without RGB, font or host state. This
// catches ambiguous controls which look different only in a particular theme.
fn ink(scene: &Scene, rect: Cells) -> String {
    let mut out = scene
        .all_ink()
        .filter(|r| !r.text.is_empty() && rect.contains(r.rect.x, r.rect.y))
        .collect::<Vec<_>>();
    out.sort_by_key(|run| (run.rect.y, run.rect.x));
    out.iter().map(|run| run.text.as_str()).collect()
}
fn part(scene: &Scene, id: &str) -> String {
    ink(
        scene,
        scene
            .region(id)
            .unwrap_or_else(|| panic!("missing {id}"))
            .rect,
    )
}
fn sample() -> Session {
    Session::new(
        "cues",
        "Control sample",
        vec![
            Field::slider("power", "功率", 0, 0, 100, "%"),
            Field::segmented("signal", "信号", "b", [("a", "蓝"), ("b", "橙")]),
            Field::text("name", "名称", "港湾", 32),
            Field::switch("auto", "自动", true),
            Field::button("run", "开始"),
            Field::text("key", "标识", "017", 32).read_only(),
            Field::switch("limit", "锁定", true).disabled(),
        ],
    )
    .unwrap()
}
#[test]
fn actions_can_be_identified_without_color_or_mouse() {
    let mut s = sample();
    let mut ui = Surface::default();
    let m = Metrics::pointer(108, 32);
    for _ in 0..THEMES.len() {
        let d = ui.render(&s, m, 0);
        geometry(d, m);
        assert!(part(d, "save").starts_with('['));
        assert!(part(d, "undo").starts_with('('));
        assert_eq!(part(d, "inc:power"), "[+]");
        assert_eq!(part(d, "dec:power"), "(−)");
        assert!(!d.region("dec:power").unwrap().actionable());
        assert!(!d.region("label:power").unwrap().actionable());
        assert!(part(d, "field:power").contains("│0 %│"));
        assert!(part(d, "range:power").starts_with('◆'));
        assert!(part(d, "field:name").contains("│港湾│"));
        assert!(part(d, "field:auto").contains("[x]"));
        assert!(part(d, "option:signal:0").contains('○'));
        assert!(part(d, "option:signal:1").contains('◉'));
        for (id, word) in [("field:key", "只读"), ("field:limit", "禁用")] {
            let n = d.region(id).unwrap();
            assert_eq!(n.role, "read");
            assert!(!n.actionable());
            assert!(n.value.contains(word));
            let painted = part(d, id);
            assert!(painted.contains(word));
            assert!(!painted.contains(['[', '│', '◆']));
        }
        for n in &d.nodes {
            assert!(!n.label.contains(['[', '◉', '◆', '│', '○']));
        }
        s.send(Intent::CycleTheme).unwrap();
    }
}

#[test]
fn reflow_never_leaves_an_inert_rail_or_a_clipped_entry_edge() {
    let s = sample();
    let mut ui = Surface::default();
    for min_w in [1, 3, 6, 8] {
        for cols in 12..=126 {
            let m = Metrics {
                cols,
                rows: 19,
                min_w,
                min_h: if min_w == 1 { 1 } else { 3 },
            };
            let d = ui.render(&s, m, 0);
            geometry(d, m);
            let thumb = d.ink.iter().filter(|r| r.text == "◆").count();
            assert_eq!(thumb, usize::from(d.region("range:power").is_some()));
            for id in ["field:name", "field:power"] {
                let text = part(d, id);
                assert_eq!(text.matches('│').count(), 2, "{m:?} {text}");
            }
            assert!(part(d, "inc:power").contains("[+]"));
            if d.region("option:signal:1").is_none() {
                assert!(part(d, "field:signal").contains('▾'));
            }
        }
    }
}

#[test]
fn navigating_a_picker_does_not_change_checked_or_saved_values() {
    for searchable in [false, true] {
        let items = [("a", "港口"), ("b", "海岸"), ("c", "远海")];
        let f = if searchable {
            Field::searchable("s", "信号", "b", items)
        } else {
            Field::choice("s", "信号", "b", items)
        };
        let mut s = Session::new("test", "选择", vec![f]).unwrap();
        let mut ui = Surface::default();
        let m = Metrics::touch(31, 24);
        s.send(Action::Activate).unwrap();
        s.send(Action::Next).unwrap();
        let d = ui.render(&s, m, 0);
        geometry(d, m);
        assert_eq!(d.focus, "pick:2");
        assert_eq!(d.region("pick:2").unwrap().checked, Some(false));
        assert_eq!(d.region("pick:1").unwrap().checked, Some(true));
        assert!(part(d, "pick:2").contains('>'));
        assert!(part(d, "pick:1").contains('◉'));
        if searchable {
            s.send(Intent::Filter {
                query: "海".into()
            })
            .unwrap();
            let d = ui.render(&s, m, 0);
            assert_eq!(d.region("pick:0").unwrap().checked, Some(true));
            assert_eq!(d.region("pick:1").unwrap().checked, Some(false));
        }
        s.send(Intent::Back).unwrap();
        assert_eq!(s.form().values()["s"], Value::Text("b".into()));
        assert!(!s.dirty());
    }
}

#[test]
fn customization_changes_ink_without_changing_input_or_saved_data() {
    let a = sample();
    let b = sample()
        .cues(Cues {
            button: ['<', '>'],
            editor: ['🌊', '\n'],
            choice: ['-', '+'],
            ..Cues::ascii()
        })
        .field_cues(
            "name",
            Cues {
                editor: ['{', '}'],
                ..Cues::default()
            },
        )
        .pointer_feedback(Tone::Warning, Tone::Positive);
    let m = Metrics::pointer(95, 25);
    let mut ua = Surface::default();
    let mut ub = Surface::default();
    let da = ua.render(&a, m, 0);
    let db = ub.render(&b, m, 0);
    assert_eq!(
        serde_json::to_value(&da.nodes).unwrap(),
        serde_json::to_value(&db.nodes).unwrap()
    );
    assert_eq!(a.document(), b.document());
    assert_eq!(part(db, "inc:power"), "<+>");
    assert!(part(db, "field:name").contains("{港湾}"));
    assert!(part(db, "field:power").contains("│0 %│"));
    assert_eq!(db.feedback, [b.theme().warning, b.theme().positive]);
    let plain = sample().style(Style::default().symbols(Symbols::ascii()));
    let d = ua.render(&plain, m, 0);
    assert!(part(d, "field:power").contains("|0 %|"));
    assert!(part(d, "option:signal:1").contains('@'));
    assert!(part(d, "range:power").contains('O'));
    let bare = sample().cues(Cues::minimal());
    let d = ua.render(&bare, m, 0);
    assert_eq!(part(d, "inc:power"), "+");
    assert!(!part(d, "field:name").contains('│'));
}

#[test]
fn modified_and_invalid_are_separate_from_focus_and_disabled() {
    let mut s = sample().validate_with(|values| {
        let mut errors = Errors::new();
        if values.get("name") == Some(&Value::Text(String::new())) {
            errors.insert("name".into(), "必填".into());
        }
        errors
    });
    let mut ui = Surface::default();
    let m = Metrics::pointer(108, 32);
    s.send(Intent::on("name", Action::Set(Value::Text(String::new()))))
        .unwrap();
    s.send(Intent::on("auto", Action::Toggle)).unwrap();
    let _ = s.send(Intent::Save);
    let d = ui.render(&s, m, 0);
    assert!(part(d, "field:auto").contains('*'));
    assert!(part(d, "field:name").contains('!'));
    assert!(part(d, "field:name").contains('>'));
    let invalid = d.region("field:name").unwrap();
    assert!(invalid.invalid && invalid.actionable());
    assert_eq!(invalid.help, "必填");
    let version = d.version;
    ui.dispatch(&mut s, Event::new(version, "field:name"))
        .unwrap();
    let d = ui.render(&s, m, 0);
    assert!(part(d, "commit").contains("[确认]"));
    assert!(part(d, "cancel").contains("[取消]"));
}

#[cfg(feature = "components")]
#[test]
fn bound_helpers_resolve_only_the_final_focused_part_and_refuse_fake_buttons() {
    struct Step;
    impl Widget for Step {
        fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
            let w = ctx.width / 2;
            let left = Cells::new(0, 0, w, ctx.row_height());
            let right = Cells::new(w, 0, w, ctx.row_height());
            assert!(p.button(left, "Add", Target::new("more", "增加", Action::Increase)));
            assert!(!p.button(
                left,
                "FAKE",
                Target::new("invalid", "不生效", Action::Decrease)
            ));
            assert!(p.entry(
                right,
                "12",
                Target::new("number", "直接输入", Action::Activate).current(true)
            ));
        }
    }
    let mut s = Session::page(
        "custom",
        "自绘",
        control(Field::stepper("width", "宽度", 12, 1, 20, ""), Step),
    )
    .unwrap()
    .field_cues(
        "width",
        Cues {
            button: ['{', '}'],
            editor: ['|', '|'],
            ..Cues::default()
        },
    )
    .style(Style::default().highlight(Highlight::Fill));
    let mut ui = Surface::default();
    let m = Metrics::touch(34, 28);
    let d = ui.render(&s, m, 0);
    geometry(d, m);
    assert_eq!(d.focus, "widget:width:number");
    assert_eq!(part(d, "widget:width:more"), "{Add}");
    assert!(part(d, "widget:width:number").starts_with('>'));
    assert!(part(d, "widget:width:number").contains("|12|"));
    assert!(d.region("widget:width:invalid").is_none());
    let v = d.version;
    ui.dispatch(&mut s, Event::new(v, "widget:width:more"))
        .unwrap();
    assert_eq!(s.form().number("width"), Some(13));
}

#[cfg(feature = "widgets")]
#[test]
fn read_only_widgets_navigation_and_pager_have_distinct_marks() {
    let s = Session::page(
        "mixed",
        "组件",
        stack(blocks![
            tabs("t", "选项卡", "a", [("a", "春"), ("b", "秋")]),
            progress("水位", 64),
            badge("离线", Tone::Warning),
            list("station", "地点", "a", [("a", "北"), ("b", "南")]),
            pagination("page", "页码", 1, 5),
            list("locked", "锁定", "a", [("a", "读一"), ("b", "读二")])
                .rows(1)
                .read_only()
        ]),
    )
    .unwrap();
    let mut ui = Surface::default();
    for m in [
        Metrics::pointer(104, 32),
        Metrics::touch(24, 12),
        Metrics::touch(12, 8),
    ] {
        let d = ui.render(&s, m, 0);
        geometry(d, m);
        assert!(part(d, "widget:t:a").contains(">◉"));
        assert!(part(d, "widget:t:b").contains('○'));
        let display = d.nodes.iter().find(|r| r.label.contains("水位")).unwrap();
        assert_eq!(display.role, "read");
        assert!(!display.actionable());
        let meter = ink(d, display.rect);
        assert!(meter.contains('▪') && meter.contains('■') && !meter.contains('◆'));
        let badge = d.nodes.iter().find(|r| r.label == "离线").unwrap();
        assert!(!part(d, &badge.id).contains('['));
        assert!(part(d, "widget:station:row-a").contains('◉'));
        assert!(part(d, "widget:station:row-b").contains('○'));
        assert_eq!(part(d, "widget:page:prev"), "(上页)");
        assert!(
            part(d, "widget:page:page").contains("│1/5│")
                || part(d, "widget:page:page").contains("│1 / 5│")
        );
        assert_eq!(part(d, "widget:page:next"), "[下页]");
        assert!(!d.region("field:locked").unwrap().actionable());
        assert!(part(d, "field:locked").contains("只读"));
    }
}

#[test]
fn compact_touch_slider_keeps_its_track_across_digit_changes() {
    let mut s = Session::page(
        "split",
        "排版",
        split(
            Field::slider("size", "正文字号", 9, 8, 32, "px"),
            Field::switch("bold", "标题加粗", false),
        )
        .minimums(36, 36),
    )
    .unwrap()
    .with_layout(fluid())
    .style(Style::default().margin(0).gap(2, 0));
    let mut ui = Surface::default();
    let m = Metrics::touch(74, 30);
    let mut old = None;
    for value in [9, 10, 18, 32] {
        s.send(Action::Set(Value::Number(value))).unwrap();
        let d = ui.render(&s, m, 0);
        geometry(d, m);
        let range = d.region("range:size").unwrap();
        assert!(range.rect.w >= m.min_w);
        assert_eq!(range.range, Some([8, value, 32]));
        assert_eq!(range.value, format!("{value} px"));
        assert_eq!(part(d, "field:size"), format!("│{value}px│"));
        let boxes = (range.rect, d.region("field:size").unwrap().rect);
        if let Some(previous) = old {
            assert_eq!(boxes, previous);
        }
        old = Some(boxes);
    }
    let phone = ui.render(&s, Metrics::touch(36, 30), 0);
    assert!(phone.region("range:size").is_none());
    assert!(phone.region("dec:size").unwrap().actionable());
    assert!(phone.region("field:size").unwrap().actionable());
}

#[test]
fn narrow_percentage_does_not_shift_or_cover_the_buttons() {
    let mut s = Session::page(
        "percent",
        "灯光",
        Field::slider("power", "光束强度", 99, 0, 100, "%"),
    )
    .unwrap()
    .with_layout(fluid())
    .style(Style::default().margin(0));
    let m = Metrics::touch(30, 25);
    let mut ui = Surface::default();
    let old = {
        let d = ui.render(&s, m, 0);
        geometry(d, m);
        assert_eq!(part(d, "field:power"), "│99%│");
        assert_eq!(
            d.region("label:power").unwrap().rect.y,
            d.region("inc:power").unwrap().rect.y
        );
        d.region("inc:power").unwrap().rect
    };
    s.send(Action::Increase).unwrap();
    let d = ui.render(&s, m, 0);
    geometry(d, m);
    assert_eq!(part(d, "field:power"), "│100%│");
    assert_eq!(d.region("field:power").unwrap().value, "100 %");
    assert_eq!(d.region("inc:power").unwrap().rect, old);
    assert!(!d.region("inc:power").unwrap().actionable());
}

#[test]
fn compact_toolbar_does_not_hide_commands_or_change_focus() {
    let mut s = sample().toolbar(Toolbar::Compact);
    let mut ui = Surface::default();
    for m in [
        Metrics::touch(12, 8),
        Metrics::touch(40, 25),
        Metrics::pointer(148, 42),
    ] {
        let d = ui.render(&s, m, 0);
        geometry(d, m);
        assert!(d.region("find").unwrap().actionable());
        assert!(d.region("save").unwrap().actionable());
        assert!(d.region("theme").is_none());
        assert_eq!(d.focus, "field:power");
    }
    s.send(Intent::Palette).unwrap();
    let entries = &s.dialog().unwrap().items;
    for label in ["撤销", "重做", "放弃修改", "操作帮助", "切换主题"] {
        assert!(entries.iter().any(|e| e.label == label));
    }
}

#[cfg(feature = "widgets")]
#[test]
fn tab_stop_tracks_the_active_view_across_wrapping_and_arrow_navigation() {
    let mut s = Session::page(
        "views",
        "分区",
        tab_view(
            "nav",
            "位置",
            "a",
            [
                ("a", "初始面板", Field::switch("sweep", "灯光", true)),
                ("b", "另一个面板", Field::switch("mail", "邮件", false)),
            ],
        ),
    )
    .unwrap();
    let mut ui = Surface::default();
    for id in ["a", "b"] {
        for m in [Metrics::touch(15, 20), Metrics::pointer(100, 26)] {
            let d = ui.render(&s, m, 0);
            geometry(d, m);
            let stops: Vec<_> = d
                .nodes
                .iter()
                .filter(|n| n.tab_stop == Some(true))
                .collect();
            assert_eq!(stops.len(), 1);
            assert_eq!(stops[0].id, format!("widget:nav:{id}"));
            assert_eq!(stops[0].id, d.focus);
            assert_eq!(
                d.nodes
                    .iter()
                    .filter(|n| n.tab_stop == Some(false) && n.actionable())
                    .count(),
                1
            );
        }
        s.send(Action::Increase).unwrap();
    }
    assert!(!s.dirty());
}
