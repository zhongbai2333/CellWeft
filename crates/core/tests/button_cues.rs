#![cfg(feature = "components")]

mod common;
use cellweft_core::{
    grid::{Event, Ink, Metrics, Scene, Surface},
    prelude::*,
};
use common::geometry;

fn runs<'a>(d: &'a Scene, id: &str) -> Vec<&'a Ink> {
    let rect = d.region(id).unwrap_or_else(|| panic!("missing {id}")).rect;
    let mut runs: Vec<_> = d
        .all_ink()
        .filter(|i| !i.text.is_empty() && rect.contains(i.rect.x, i.rect.y))
        .collect();
    runs.sort_by_key(|i| (i.rect.y, i.rect.x));
    for (i, ink) in runs.iter().enumerate() {
        assert!(ink.rect.right() <= rect.right() && ink.rect.end() <= rect.end());
        for other in &runs[..i] {
            assert!(
                other.rect.end() <= ink.rect.y
                    || other.rect.right() <= ink.rect.x
                    || ink.rect.right() <= other.rect.x,
                "{id} double paints {ink:?} over {other:?}"
            );
        }
    }
    runs
}
fn text(d: &Scene, id: &str) -> String {
    runs(d, id).iter().map(|i| i.text.as_str()).collect()
}
fn app() -> Session {
    Session::pages(
        "test",
        [
            Page::new(
                "home",
                "首页",
                stack(blocks![
                    primary("go", "继续"),
                    link("next", "长夜 · 海上", "detail"),
                    button("clear", "清除"),
                    primary("framed", "保留边框").button_cue(ButtonCue::Framed),
                    button("off", "锁定")
                        .button_cue(ButtonCue::Navigate)
                        .disabled()
                ]),
            ),
            Page::new(
                "detail",
                "详情",
                stack(blocks![
                    disclosure("more", "详情", Field::switch("on", "启用", true)),
                    command("close", "完成", Intent::Back)
                ]),
            ),
        ],
    )
    .unwrap()
    .chrome(Chrome::minimal())
}

#[test]
fn only_opted_in_commands_change_and_back_stays_a_single_touch_target() {
    let mut view = Surface::default();
    let m = Metrics::touch(39, 40);
    let s = app();
    let d = view.render(&s, m, 0);
    assert!(text(d, "field:go").contains("[ 继续 ]"));
    assert_eq!(text(d, "field:next"), "[长夜 · 海上]");
    let original = d.region("field:next").unwrap().rect;
    let mut s = s.directional_buttons();
    let d = view.render(&s, m, 0);
    geometry(d, m);
    assert_eq!(text(d, "field:go"), ">继续");
    assert_eq!(text(d, "field:next"), "长夜 · 海上→");
    assert_eq!(d.region("field:next").unwrap().rect, original);
    assert_eq!(d.region("field:next").unwrap().label, "长夜 · 海上");
    assert_eq!(text(d, "field:clear"), "[清除]");
    assert_eq!(text(d, "field:framed"), "[ 保留边框 ]");
    assert_eq!(text(d, "field:off"), "(锁定)");
    assert!(!d.region("field:off").unwrap().actionable());
    let event = Event::new(d.version, "field:next");
    view.dispatch(&mut s, event).unwrap();
    assert_eq!(s.page_id(), "detail");
    let d = view.render(&s, m, 0);
    geometry(d, m);
    assert_eq!(text(d, "back"), "← 返回");
    assert_eq!(d.region("back").unwrap().label, "返回");
    assert_eq!(text(d, "field:close"), "←完成");
    assert_eq!(text(d, "field:more"), ">▸详情");
    assert_eq!(d.region("field:more").unwrap().expanded, Some(false));
    assert!(!d.region("field:more").unwrap().opens_dialog);
    let event = Event::new(d.version, "field:more");
    view.dispatch(&mut s, event).unwrap();
    let d = view.render(&s, m, 0);
    assert_eq!(text(d, "field:more"), ">▾详情");
    assert_eq!(d.region("field:more").unwrap().expanded, Some(true));
    let event = Event::new(d.version, "back");
    view.dispatch(&mut s, event).unwrap();
    assert_eq!(s.page_id(), "detail");
    assert!(!s.form().visible("on"));
    s.send(Intent::Back).unwrap();
    assert_eq!(s.form().focus_id(), Some("next"));
}

#[test]
fn values_and_markers_fit_without_moving_the_hit_box_or_leaking_into_names() {
    let s = Session::page(
        "test",
        "选项",
        stack(blocks![
            button("a", "格式 · 下载后选择").button_cue(ButtonCue::NavigateValue),
            button("b", "外观 · 番茄夜读").button_cue(ButtonCue::MenuValue),
            button("c", "打开 · 下册").button_cue(ButtonCue::Navigate),
            button("d", "书名 · 一 · 二").button_cue(ButtonCue::MenuValue),
            button("e", "菜单").button_cue(ButtonCue::Menu),
        ]),
    )
    .unwrap()
    .chrome(Chrome::minimal())
    .with_layout(fullscreen())
    .style(Style::default().margin(0).control_padding(2));
    let mut view = Surface::default();
    for cols in 12..=92 {
        for m in [Metrics::pointer(cols, 50), Metrics::touch(cols, 50)] {
            let tty = Scene::terminal(&s, m, 0);
            for d in [&tty, view.render(&s, m, 0)] {
                geometry(d, m);
                // The trailing cue spans the whole target even when a
                // value wraps. Check its column separately from text order.
                for (id, marker, caption) in [
                    ("field:a", "→", ">格式下载后选择"),
                    ("field:b", "▾", "外观番茄夜读"),
                    ("field:c", "→", "打开 · 下册"),
                    ("field:d", "▾", "书名一 · 二"),
                    ("field:e", "▾", "菜单"),
                ] {
                    let ink = runs(d, id);
                    let mut marks = ink.iter().filter(|i| i.text == marker);
                    let mark = marks.next().unwrap();
                    assert!(marks.next().is_none());
                    assert_eq!(mark.rect.h, d.region(id).unwrap().rect.h);
                    let label: String = ink
                        .iter()
                        .filter(|i| i.text != marker)
                        .map(|i| i.text.as_str())
                        .collect();
                    assert_eq!(label, caption, "{m:?} {id}");
                    assert!(
                        ink.iter()
                            .filter(|i| i.text != marker)
                            .all(|i| i.rect.right() < mark.rect.x)
                    );
                }
                assert_eq!(d.region("field:a").unwrap().label, "格式 · 下载后选择");
                assert!(!d.region("field:a").unwrap().opens_dialog);
                assert!(d.region("field:b").unwrap().opens_dialog);
                assert!(d.region("field:e").unwrap().opens_dialog);
                if cols >= 28 {
                    let ink = runs(d, "field:b");
                    assert_eq!(ink[0].color, d.theme.foreground);
                    assert_eq!(ink[2].color, d.theme.muted);
                    assert_eq!(ink[6].color, d.theme.accent);
                    assert_eq!(ink[5].rect.right() + 1, ink[6].rect.x);
                    assert_eq!(
                        ink[6].rect.right() + 2,
                        d.region("field:b").unwrap().rect.right()
                    );
                }
            }
        }
    }
}

#[test]
fn live_shortcuts_respect_ascii_invalid_icons_and_double_width_characters() {
    let day = std::rc::Rc::new(std::cell::Cell::new(false));
    let state = day.clone();
    let shortcut = live_action(button("mode", "模式"), move |_| {
        if state.get() {
            ("白天".into(), ButtonCue::Icon('日'))
        } else {
            ("夜间".into(), ButtonCue::Icon('☾'))
        }
    });
    let mut s = Session::page(
        "test",
        "快捷键",
        stack(blocks![
            shortcut,
            button("thin", "一二三四五").button_cue(ButtonCue::Icon('☀')),
            button("zero", "组合").button_cue(ButtonCue::Icon('\u{0301}')),
            button("bad", "控制").button_cue(ButtonCue::Icon('\n')),
            button("more", "选择").button_cue(ButtonCue::Menu),
            button("next", "跳转").button_cue(ButtonCue::Navigate),
            button("last", "返回").button_cue(ButtonCue::Back)
        ]),
    )
    .unwrap()
    .chrome(Chrome::minimal())
    .with_layout(fullscreen())
    .style(Style::default().margin(0));
    let m = Metrics::pointer(12, 38);
    let d = Scene::terminal(&s, m, 0);
    assert_eq!(text(&d, "field:mode"), ">☾夜间");
    assert_eq!(text(&d, "field:thin"), "一二三四五");
    assert_eq!(d.region("field:thin").unwrap().rect.h, 1);
    assert_eq!(text(&d, "field:zero"), "组合");
    assert_eq!(text(&d, "field:bad"), "控制");
    day.set(true);
    s.refresh_view();
    let d = Scene::terminal(&s, m, 0);
    assert_eq!(text(&d, "field:mode"), ">日白天");
    let ink = runs(&d, "field:mode");
    assert_eq!(ink[1].rect.w, 2);
    assert_eq!(ink[1].rect.right() + 1, ink[2].rect.x);
    assert_eq!(d.region("field:mode").unwrap().label, "白天");
    let s = s.style(Style::default().symbols(Symbols::ascii()));
    let d = Scene::terminal(&s, m, 0);
    assert_eq!(text(&d, "field:mode"), ">白天");
    assert_eq!(text(&d, "field:more"), "选择v");
    assert_eq!(text(&d, "field:next"), "跳转>");
    assert_eq!(text(&d, "field:last"), "<返回");
}

#[test]
fn styled_commands_require_real_buttons_and_valid_destinations() {
    let make = |field, intent| {
        Session::pages(
            "test",
            [
                Page::new("home", "首页", bind_command(field, intent)),
                Page::new("prefs", "设置", command("close", "返回", Intent::Back)),
            ],
        )
    };
    assert!(make(Field::text("name", "名称", "", 10), Intent::Quit).is_err());
    assert!(make(button("open", "打开"), Intent::push("missing")).is_err());
    assert!(make(button("open", "打开"), Intent::on("open", Action::Activate)).is_err());
    let mut s = make(
        Field::button("open", "设置").button_cue(ButtonCue::Icon('⚙')),
        Intent::push("prefs"),
    )
    .unwrap()
    .directional_buttons();
    let d = Scene::terminal(&s, Metrics::touch(26, 22), 0);
    assert_eq!(text(&d, "field:open"), ">⚙设置");
    assert_eq!(d.region("field:open").unwrap().label, "设置");
    s.send(Action::Activate).unwrap();
    assert_eq!(s.page_id(), "prefs");
    s.send(Intent::Back).unwrap();
    assert_eq!(s.form().focus_id(), Some("open"));
}

#[test]
fn live_labels_keep_custom_cues_and_fill_contrast() {
    let mut s = Session::page(
        "test",
        "按键",
        stack(blocks![
            live_label(
                primary("export", "导出").button_cue(ButtonCue::Icon('↓')),
                |_| "导出 · TXT".into()
            ),
            button("settings", "外观 · 夜读").button_cue(ButtonCue::MenuValue),
            button("warn", "移除").tone(Tone::Warning)
        ]),
    )
    .unwrap()
    .directional_buttons()
    .style(Style::default().highlight(Highlight::Fill));
    let mut view = Surface::default();
    for _ in 0..THEMES.len() {
        for id in ["export", "settings"] {
            s.send(Intent::on(id, Action::Focus)).unwrap();
            let d = view.render(&s, Metrics::pointer(44, 20), 0);
            assert!(text(d, "field:export").contains("↓导出 · TXT"));
            assert!(text(d, "field:settings").contains("外观夜读▾"));
            assert!(
                runs(d, &format!("field:{id}"))
                    .iter()
                    .all(|i| i.color == d.theme.background)
            );
            assert!(
                runs(d, "field:warn")
                    .iter()
                    .all(|i| i.color == d.theme.warning)
            );
        }
        s.send(Intent::CycleTheme).unwrap();
    }
}
