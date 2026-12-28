mod common;
use cellweft_core::{
    Intent,
    grid::{Metrics, Scene, Surface},
    prelude::*,
};
use common::geometry;

fn outline(scene: &Scene) -> Vec<(&str, u8, &str)> {
    scene
        .nodes
        .iter()
        .filter_map(|n| {
            assert_eq!(n.level.is_some(), n.role == "heading");
            n.level.map(|level| {
                assert!(!n.actionable() && n.intent.is_none() && n.tab_stop.is_none());
                (n.id.as_str(), level, n.label.as_str())
            })
        })
        .collect()
}

fn pair() -> (Block, Block) {
    let a = section("索引", [Field::switch("a", "屏蔽", false)]);
    let b = section("内容", [Field::button("b", "检查")]);
    (a, b)
}

#[test]
fn presets_have_distinct_space_budgets_and_the_same_order() {
    let (a, b) = pair();
    let builds = [
        (Composition::monitor(a.clone(), b.clone()), 80, 3, 2),
        (Composition::editor(a.clone(), b.clone()), 79, 3, 2),
        (Composition::browse(a, b), 67, 1, 2),
    ];
    for (layout, threshold, left, right) in builds {
        let mut app = layout
            .before(lead("先看这个"))
            .after(note("补充说明"))
            .build("pair", "任务")
            .unwrap()
            .responsive(|_, p| p.style.margin = Some(0));
        app.send(Intent::on("a", Action::Toggle)).unwrap();
        app.send(Intent::on("b", Action::Focus)).unwrap();
        let mut surface = Surface::default();
        for cols in [12, 21, threshold - 1, threshold, 118, 246, 600, 21] {
            for m in [Metrics::touch(cols, 28), Metrics::pointer(cols, 48)] {
                let scene = surface.render(&app, m, 0);
                geometry(scene, m);
                let a = scene.region("section:0").unwrap().rect;
                let b = scene.region("section:1").unwrap().rect;
                assert_eq!(a.y == b.y, cols >= threshold, "{m:?}");
                if cols >= threshold {
                    assert_eq!(b.right(), cols);
                    assert!(a.right() < b.x);
                    if cols >= 118 {
                        assert_eq!(a.w, (a.w + b.w) * left / (left + right));
                    }
                } else {
                    assert_eq!((a.x, a.w), (b.x, b.w));
                }
                let indices = [
                    "text:0",
                    "section:0",
                    "field:a",
                    "section:1",
                    "field:b",
                    "text:1",
                ]
                .map(|id| scene.nodes.iter().position(|n| n.id == id).unwrap());
                assert!(indices.windows(2).all(|pair| pair[0] < pair[1]));
                assert!(scene.region("text:0").unwrap().rect.end() <= a.y);
                assert!(
                    scene.region("text:1").unwrap().rect.y
                        >= scene.region("field:b").unwrap().rect.end()
                );
                assert_eq!(scene.focus, "field:b");
                assert!(scene.region("undo").is_none());
                assert_eq!(app.form().values()["a"], Value::Flag(true));
            }
        }
        app.send(Intent::Undo).unwrap();
        assert!(!app.dirty());
    }
}

#[test]
fn choosing_a_preset_does_not_lock_the_author_into_it() {
    let (a, b) = pair();
    let form = Composition::form(stack([a.clone(), b.clone()]))
        .build("form", "资料")
        .unwrap();
    let limited = Scene::terminal(&form, Metrics::pointer(300, 40), 0);
    let main = limited.panes.unwrap().main;
    assert!(main.w <= 80 && main.x * 2 + main.w == 300);

    let custom = form
        .with_layout(fluid())
        .toolbar(Toolbar::Full)
        .style(Style::default().gap(9, 2).margin(0))
        .hierarchy(Hierarchy::default());
    let full = Scene::terminal(&custom, Metrics::pointer(300, 40), 0);
    assert_eq!(full.panes.unwrap().main.w, 300);
    assert!(full.region("undo").is_some());

    let work = Composition::workbench(stack([a.clone(), b.clone()]))
        .build("work", "工作台")
        .unwrap()
        .panel("预览", |_| "结果".to_owned());
    let wide = Scene::terminal(&work, Metrics::pointer(212, 50), 0);
    assert!(wide.panes.unwrap().preview.is_some() && wide.panes.unwrap().navigation.is_some());
    let small = Scene::terminal(&work, Metrics::touch(40, 34), 0);
    assert!(small.panes.unwrap().preview.is_none() && small.region("preview").is_some());

    let body = Composition::browse(a, b)
        .ratio(2, 1)
        .minimums(18, 19)
        .into_block();
    let embedded = Composition::custom(frame(body))
        .build("custom", "自定义")
        .unwrap();
    let scene = Scene::terminal(&embedded, Metrics::pointer(160, 50), 0);
    let left = scene.region("section:0").unwrap().rect;
    let right = scene.region("section:1").unwrap().rect;
    assert_eq!(left.w, (left.w + right.w) * 2 / 3);
    // Local minima, not the viewport width, decide whether these two panes fit.
    let constrained = embedded.with_layout(centered(40));
    let same = Scene::terminal(&constrained, Metrics::pointer(160, 50), 0);
    assert!(same.region("section:0").unwrap().rect.y < same.region("section:1").unwrap().rect.y);
}

#[test]
fn wrapping_is_visual_only_and_levels_do_not_depend_on_column_count() {
    let name = "含组合字 e\u{301} 和 👩‍👩‍👧‍👦 的中文标题，不能裁掉结尾";
    let p = lead("先读这一行\n下一行照常读").measure(20).marker("**");
    let ui = Session::page(
        "outline",
        name,
        grid(
            2,
            26,
            [
                section(
                    name,
                    blocks![
                        p.clone(),
                        frame(section("子节", [Field::switch("a", "测试", false)]))
                    ],
                ),
                section("后记", [note("后记之外")]),
            ],
        ),
    )
    .unwrap()
    .with_layout(fluid());
    let mut surface = Surface::default();
    for cols in [12, 13, 24, 33, 54, 68, 125, 220, 24] {
        let m = Metrics::touch(cols, 26);
        let scene = surface.render(&ui, m, 0);
        geometry(scene, m);
        assert_eq!(
            outline(scene),
            [
                ("title", 1, name),
                ("section:0", 2, name),
                ("section:1", 3, "子节"),
                ("section:2", 2, "后记")
            ]
        );
        let title = scene.region("section:0").unwrap().rect;
        let text = scene.region("text:0").unwrap();
        assert!(title.end() <= text.rect.y);
        assert_eq!(text.label, p.text());
        assert_eq!(text.rect.h, p.height(text.rect.w));
        if cols <= 24 {
            assert!(scene.region("title").unwrap().rect.h > 1 && title.h > 1);
        }
        let ink = scene
            .ink
            .iter()
            .filter(|ink| title.contains(ink.rect.x, ink.rect.y))
            .map(|ink| ink.text.as_str())
            .collect::<String>();
        assert!(ink.contains(name), "{cols} {ink:?}");
        assert_eq!(ui.form().current().unwrap().group, "子节");
        let wire = serde_json::to_value(scene).unwrap();
        assert_eq!(
            wire["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["id"] == "section:1")
                .unwrap()["level"],
            3
        );
        assert_eq!(outline(&Scene::terminal(&ui, m, 0)), outline(scene));
    }
}

#[test]
fn local_spacing_and_style_do_not_leak_or_manufacture_stops() {
    let treatment = TextStyle {
        marker: "##",
        bold: true,
        tone: Tone::Positive,
        ..Default::default()
    };
    let a = Section::new(
        "第一组",
        blocks![
            flow(0, [lead("提醒").marker("!"), note("细节")]),
            Field::switch("safe", "确认", false)
        ],
    )
    .gap(2)
    .style(treatment);
    let b = section(
        "第二组",
        [paragraph("普通文本")
            .measure(2)
            .marker("ignored")
            .indent(u16::MAX)],
    );
    let ui = Composition::form(stack(blocks![a, b]))
        .build("palette", "颜色")
        .unwrap()
        .style(Style::default().gap(3, 1))
        .hierarchy(Hierarchy {
            title: Tone::Positive,
            section: Some(TextStyle {
                marker: "==",
                tone: Tone::Foreground,
                ..Default::default()
            }),
            ..Hierarchy::quiet()
        });
    let d = Scene::terminal(&ui, Metrics::pointer(80, 42), 0);
    let rect = |id| d.region(id).unwrap().rect;
    assert_eq!(rect("text:1").y, rect("text:0").end());
    assert_eq!(rect("field:safe").y, rect("text:1").end() + 2);
    assert_eq!(rect("section:1").y, rect("field:safe").end() + 1);
    assert_eq!(rect("text:2").h, 4);
    for (id, mark, bold, color) in [
        ("section:0", "##", true, d.theme.positive),
        ("section:1", "==", false, d.theme.foreground),
        ("text:0", "!", true, d.theme.foreground),
    ] {
        let area = rect(id);
        assert!(d.ink.iter().any(|i| area.contains(i.rect.x, i.rect.y)
            && i.text == mark
            && i.bold == bold
            && i.color == color));
        assert!(!d.region(id).unwrap().label.contains(mark));
    }
    assert!(
        d.ink
            .iter()
            .any(|i| i.text == "细" && i.rect.x == rect("text:1").x + 2)
    );
    assert!(d.ink.iter().all(|i| !i.text.contains("ignored")));
    assert_eq!(ui.form().fields().len(), 1);
    assert_eq!(d.focus, "field:safe");
}

#[test]
fn deep_sections_saturate_and_unwind_even_inside_frames() {
    let mut nested: Block = Field::button("open", "开").into();
    for _ in 0..8 {
        nested = frame(section("同名", [nested])).into();
    }
    let s = Composition::custom(stack([nested, section("同名", [paragraph("尾")])]))
        .build("same", "同名")
        .unwrap();
    for m in [Metrics::touch(12, 6), Metrics::pointer(248, 52)] {
        let scene = Scene::terminal(&s, m, 0);
        geometry(&scene, m);
        assert_eq!(
            outline(&scene)
                .iter()
                .map(|(_, l, _)| *l)
                .collect::<Vec<_>>(),
            [1, 2, 3, 4, 5, 6, 6, 6, 6, 2]
        );
    }
}

#[cfg(feature = "components")]
#[test]
fn hidden_descendants_take_their_section_frame_and_gutter_with_them() {
    let body = Composition::browse(
        frame(section(
            "筛选",
            [stack([when(
                "show",
                Value::Flag(true),
                section("可选", [Field::button("apply", "应用")]),
            )])],
        )),
        section(
            "内容",
            blocks![
                live_text(|s| lead(if s.form().flag("show") == Some(true) {
                    "已显示"
                } else {
                    "未显示"
                })),
                Field::button("open", "打开")
            ],
        ),
    )
    .before(Field::switch("show", "筛选", false));
    let mut s = body.build("conditional", "浏览").unwrap();
    let mut surface = Surface::default();
    for shown in [false, true, false] {
        for m in [Metrics::touch(26, 32), Metrics::pointer(140, 60)] {
            let d = surface.render(&s, m, 0);
            geometry(d, m);
            let outline = outline(d);
            assert_eq!(outline.len(), if shown { 4 } else { 2 });
            assert_eq!(outline.last(), Some(&("section:2", 2, "内容")));
            assert_eq!(d.region("field:apply").is_some(), shown);
            let detail = d.region("section:2").unwrap().rect;
            if !shown {
                assert_eq!(detail.w, d.panes.unwrap().main.w);
                assert_eq!(detail.y, d.region("field:show").unwrap().rect.end() + 1);
            }
            assert!(
                d.nodes
                    .iter()
                    .any(|n| n.label == if shown { "已显示" } else { "未显示" }
                        && n.role == "read"
                        && !n.actionable())
            );
            let mut groups = vec![];
            s.layout().unwrap().visit_visible(s.form(), &mut |n| {
                if let Layout::Section { index, .. } = n {
                    groups.push(*index)
                }
            });
            assert_eq!(groups, if shown { vec![0, 1, 2] } else { vec![2] });
        }
        s.send(Intent::on("show", Action::Toggle)).unwrap();
    }
}

#[cfg(feature = "art")]
#[test]
fn numeric_emphasis_is_one_reading_even_when_the_picture_cannot_fit() {
    let mut s = Composition::monitor(
        readout("强度", "%", |s| s.form().number("n").unwrap()),
        Field::stepper("n", "功率", 99, 0, 100, "%"),
    )
    .build("lamp", "灯")
    .unwrap();
    let mut ui = Surface::default();
    for (n, art) in [(99, true), (100, true), (100, false)] {
        for (w, h) in [(130, 38), (20, 16), (12, 35), (60, 31)] {
            let m = Metrics::pointer(w, h);
            let d = ui.render(&s, m, 0);
            geometry(d, m);
            let readings = d
                .nodes
                .iter()
                .filter(|r| r.role == "read")
                .collect::<Vec<_>>();
            assert_eq!(readings.len(), 1);
            assert_eq!(readings[0].label, format!("强度  {n}%"));
            let expanded = art && h >= 32 && w >= 24;
            assert_eq!(
                d.ink.iter().any(|i| i.text == "▀" || i.text == "▄"),
                expanded
            );
            assert_eq!(readings[0].rect.h == 4, expanded);
            assert_eq!(d.focus, "field:n");
        }
        s.send(if n == 99 {
            Intent::on("n", Action::Increase)
        } else {
            Intent::Art
        })
        .unwrap();
    }
    let overflow = Session::page(
        "large",
        "极值",
        readout("读数", " kW", |_| i32::MIN).digits(2),
    )
    .unwrap();
    let d = Scene::terminal(&overflow, Metrics::pointer(128, 40), 0);
    assert!(d.nodes.iter().any(|n| n.label == "读数  -2147483648 kW"));
    assert!(!d.ink.iter().any(|i| i.text == "▀"));
}

#[test]
fn long_preview_and_editor_headings_stay_whole_and_clear_the_next_control() {
    use cellweft_core::grid::Event;
    let label = "主光束亮度与夜航时的可见距离".repeat(5);
    let title = "雾角及相邻站点的实时预览".repeat(6);
    let mut s = Composition::workbench(section("灯塔", [Field::text("name", &label, "东岸", 16)]))
        .build("title", "值守")
        .unwrap()
        .panel(&title, |_| "距离 200 米".into());
    let mut view = Surface::default();
    let wide = Metrics::touch(168, 38);
    let d = view.render(&s, wide, 0);
    geometry(d, wide);
    let preview = d.region("preview:title").unwrap();
    assert_eq!((preview.level, &preview.label), (Some(2), &title));
    assert!(preview.rect.h > 2);
    assert!(preview.rect.right() < d.region("preview:open").unwrap().rect.x);
    assert!(preview.rect.end() <= d.region("preview:body").unwrap().rect.y);
    let narrow = Metrics::touch(16, 10);
    s.send(Intent::Panel).unwrap();
    for (operation, expected) in [("panel", title), ("edit", format!("编辑{label}"))] {
        if operation == "edit" {
            s.send(Intent::Back).unwrap();
            let version = view.render(&s, narrow, 0).version;
            view.dispatch(&mut s, Event::new(version, "field:name"))
                .unwrap();
        } else {
            let tty = Scene::terminal(&s, narrow, 0);
            geometry(&tty, narrow);
            assert_eq!(tty.region("title").unwrap().rect.h, 1);
            assert_eq!(outline(&tty), [("title", 1, expected.as_str())]);
        }
        for m in [narrow, wide, narrow] {
            let d = view.render(&s, m, 0);
            geometry(d, m);
            assert_eq!(d.scope, operation);
            assert_eq!(outline(d), [("title", 1, expected.as_str())]);
            let head = d.region("title").unwrap().rect;
            assert!(head.h > 1);
            assert!(
                d.nodes
                    .iter()
                    .all(|n| n.id == "title" || n.rect.y >= head.end())
            );
        }
    }
}

#[cfg(feature = "widgets")]
#[test]
fn charts_can_fill_the_first_viewport_without_stealing_the_legend() {
    let make = |height: ChartHeight| {
        Composition::custom(flow(
            0,
            blocks![
                bar_chart("库存", [1, 3], height, Tone::Foreground),
                note("昨天与今天"),
                bar_chart("固定", [2, 1], 5, Tone::Foreground),
            ],
        ))
        .build("plot", "比较")
        .unwrap()
    };
    let fit = ChartHeight::fit(4, 14);
    let normal = make(fit);
    let reserved = make(fit.reserve(3));
    let below = make(fit.reserve(u16::MAX));
    for touch in [false, true] {
        let mut view = Surface::default();
        let heights = [8, 21, 80, 21, 8].map(|rows| {
            let m = if touch {
                Metrics::touch(38, rows)
            } else {
                Metrics::pointer(90, rows)
            };
            let measure = |d: &Scene| {
                geometry(d, m);
                let find = |label: &str| {
                    d.nodes
                        .iter()
                        .find(|n| n.label.starts_with(label))
                        .unwrap()
                        .rect
                };
                let chart = find("库存");
                assert_eq!(chart.end(), find("昨天").y);
                assert_eq!(find("固定").h, 6);
                chart.h
            };
            let pair = [&normal, &reserved, &below].map(|session| {
                let cell = measure(&Scene::terminal(session, m, 0));
                let window = measure(view.render(session, m, 0));
                (cell, window)
            });
            assert_eq!(pair[2], (5, 5));
            for (free, held) in [(pair[0].0, pair[1].0), (pair[0].1, pair[1].1)] {
                assert!((5..=15).contains(&held));
                assert!((held..=held + 3).contains(&free));
            }
            pair
        });
        assert_eq!(heights[0][0], (5, 5));
        assert_eq!(heights[2][1], (15, 15));
        assert!(heights[1][0].0 > heights[1][1].0);
        assert!(heights[1][0].1 > heights[1][1].1);
        assert_eq!(heights[0], heights[4]);
        assert_eq!(heights[1], heights[3]);
    }
}

#[test]
fn a_breakpoint_can_change_emphasis_without_changing_structure_or_local_overrides() {
    let s = Composition::workbench(stack(blocks![
        section("全局", [Field::switch("a", "选项 A", true)]),
        Section::new("局部", [Field::switch("b", "选项 B", false)]).style(TextStyle {
            marker: "++",
            ..TextStyle::default()
        }),
    ]))
    .build("ink", "页面")
    .unwrap()
    .panel("预览", |_| "正文".into())
    .hierarchy(Hierarchy {
        section: Some(TextStyle {
            marker: "##",
            ..TextStyle::default()
        }),
        ..Hierarchy::quiet()
    })
    .responsive(|m, page| {
        if m.cols < 50 {
            page.hierarchy.title = Tone::Positive;
            page.hierarchy.section = Some(TextStyle {
                marker: ":",
                ..TextStyle::default()
            });
        }
    });
    let mut view = Surface::default();
    for cols in [192, 33, 192] {
        let m = Metrics::touch(cols, 36);
        let d = view.render(&s, m, 0);
        geometry(d, m);
        let has = |id: &str, marker: &str| {
            let r = d.region(id).unwrap().rect;
            d.ink
                .iter()
                .any(|i| r.contains(i.rect.x, i.rect.y) && i.text == marker)
        };
        assert!(has("section:1", "++"));
        assert_eq!(d.focus, "field:a");
        assert_eq!(d.region("section:0").unwrap().level, Some(2));
        assert_eq!(d.region("section:1").unwrap().level, Some(2));
        let tone = if cols < 50 {
            assert!(has("section:0", ":"));
            d.theme.positive
        } else {
            for id in ["section:0", "navigation", "preview:title"] {
                assert!(has(id, "##"), "{id}");
            }
            d.theme.accent
        };
        let header = d.region("title").unwrap().rect;
        assert!(
            d.ink
                .iter()
                .any(|i| header.contains(i.rect.x, i.rect.y) && i.color == tone)
        );
    }
}
