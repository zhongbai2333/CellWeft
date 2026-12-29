#![cfg(feature = "overlays")]
use cellweft_core::{
    grid::{Event, FrameTime, Metrics, Scene, Surface},
    prelude::*,
};

fn form() -> Session {
    Session::new(
        "options",
        "选项",
        vec![
            Field::choice("format", "格式", "epub", [("epub", "EPUB"), ("txt", "TXT")]),
            Field::text("name", "名称", "test", 40),
            Field::button("show", "详情"),
        ],
    )
    .unwrap()
    .overlays(OverlayStyle::default())
    .on_button(|id, _| match id {
        "show" => Response::Popup(
            Popup::new("书籍操作")
                .body("请选择处理方式")
                .action("稍后处理", Intent::Back)
                .command("立即处理", "now")
                .hint("仅本书"),
        ),
        "now" => Response::Toast(Toast::success("已处理")),
        _ => unreachable!(),
    })
}

fn bounds(scene: &Scene) {
    for r in scene
        .nodes
        .iter()
        .map(|n| n.rect)
        .chain(scene.all_ink().map(|i| i.rect))
    {
        assert!(
            r.end() <= scene.rows && r.right() <= scene.cols,
            "{r:?} {:?} {}",
            scene.viewport(),
            scene.scope
        );
    }
    if let Some(frame) = &scene.overlay {
        for r in scene.nodes.iter().map(|n| n.rect) {
            assert!(
                r.x > frame.rect.x
                    && r.y > frame.rect.y
                    && r.right() < frame.rect.right()
                    && r.end() < frame.rect.end(),
                "{r:?} {frame:?}"
            );
        }
        assert!(frame.rect.end() <= usize::from(scene.viewport().rows));
        assert_eq!(scene.footer, 0);
    }
    if let Some(f) = scene.flash() {
        assert!(f.rect.end() <= usize::from(scene.viewport().rows));
        assert!(f.rect.right() <= scene.cols);
        assert!(
            f.ink
                .iter()
                .all(|i| i.rect.end() <= f.rect.h && i.rect.right() <= f.rect.w)
        );
    }
}

#[test]
fn choice_is_anchored_or_docked_and_never_exposes_the_underlying_controls() {
    let mut s = form();
    let mut surface = Surface::default();
    let m = Metrics::pointer(100, 32);
    let page = surface.render_at(&s, m, FrameTime::at(0));
    let source = page.region("field:format").unwrap().rect;
    let v = page.version;
    surface
        .dispatch(&mut s, Event::new(v, "field:format"))
        .unwrap();
    let panel = surface.render_at(&s, m, FrameTime::at(1));
    bounds(panel);
    let frame = panel.overlay.as_ref().unwrap();
    assert_eq!(frame.placement, Placement::Anchor);
    assert_eq!(frame.rect.y, source.end());
    assert_eq!(frame.rect.right(), source.right());
    assert_eq!(panel.scope, "choose");
    assert!(panel.region("field:show").is_none());
    assert!(panel.region("pick:1").is_some());
    let v1 = panel.version;
    assert_eq!(
        surface.dispatch(&mut s, Event::new(v, "field:show")),
        Err(Reject::Stale)
    );
    let phone = surface.render_at(&s, Metrics::touch(38, 24), FrameTime::at(2));
    let frame = phone.overlay.as_ref().unwrap();
    assert_eq!(frame.placement, Placement::Bottom);
    assert_eq!(frame.rect.end(), 24);
    assert!(
        phone
            .nodes
            .iter()
            .filter(|n| n.intent.is_some())
            .all(|n| n.rect.h >= 2 && n.rect.w >= 6)
    );
    let v2 = phone.version;
    assert_eq!(
        surface.dispatch(&mut s, Event::new(v1, "pick:1")),
        Err(Reject::Stale)
    );
    surface.dispatch(&mut s, Event::new(v2, "back")).unwrap();
    let page = surface.render_at(&s, m, FrameTime::at(3));
    assert_eq!(page.focus, "field:format");
    assert!(!s.dirty());
    assert_eq!(s.page_depth(), 0);
}

#[test]
fn popup_commands_are_private_and_keep_draft_history_and_trigger() {
    let mut s = form();
    let mut ui = Surface::default();
    let m = Metrics::touch(90, 32);
    s.send(Intent::on("name", Action::Set(Value::Text("Draft".into()))))
        .unwrap();
    let before = s.document();
    s.send(Intent::on("show", Action::Activate)).unwrap();
    assert_eq!(s.open_popup(Popup::new("替换")), Err(Reject::Blocked));
    assert_eq!(s.show_splash(Splash::new("替换")), Err(Reject::Blocked));
    let panel = ui.render_at(&s, m, FrameTime::at(4));
    assert_eq!(panel.scope, "popup");
    assert_eq!(panel.overlay.as_ref().unwrap().placement, Placement::Center);
    assert_eq!(panel.region("pick:1").unwrap().help, "仅本书");
    assert!(!serde_json::to_string(panel).unwrap().contains("\"now\""));
    assert!(panel.nodes.iter().all(|n| !n.id.starts_with("field:")));
    let v = panel.version;
    ui.dispatch(&mut s, Event::new(v, "pick:1")).unwrap();
    let page = ui.render_at(&s, m, FrameTime::at(7));
    assert_eq!(page.focus, "field:show");
    assert_eq!(page.notice.text, "已处理");
    assert!(page.flash().is_some());
    assert_eq!(before, s.document());
    assert!(s.can_undo());
    assert!(s.dialog().is_none());
    assert_eq!(
        ui.dispatch(&mut s, Event::new(v, "pick:1")),
        Err(Reject::Stale)
    );
}

#[test]
fn responsive_placement_clips_the_backdrop_not_the_content() {
    for &(cols, rows) in &[
        (12, 6),
        (16, 7),
        (24, 14),
        (32, 18),
        (41, 22),
        (58, 28),
        (80, 32),
        (132, 38),
        (300, 48),
    ] {
        for min_h in 1..=4 {
            let mut s = form();
            let mut ui = Surface::default();
            let m = Metrics {
                cols,
                rows,
                min_h,
                min_w: if min_h == 1 { 1 } else { 8 },
            };
            let t = FrameTime::at(15);
            s.toast(Toast::warning("Mixed 中英文提醒").width(1));
            bounds(ui.render_at(&s, m, t));
            let body = "一\n二\n三\n四\n五\n六\n七\n八";
            for placement in [
                Placement::Page,
                Placement::Anchor,
                Placement::Center,
                Placement::Bottom,
            ] {
                s.open_popup(Popup::new("标题").body(body).style(OverlayStyle {
                    width: u16::MAX,
                    padding: 12,
                    placement,
                    ..Default::default()
                }))
                .unwrap();
                for scene in [ui.render_at(&s, m, t), &Scene::terminal(&s, m, 0)] {
                    bounds(scene);
                    assert!(scene.flash().is_none());
                    assert!(scene.region("description").unwrap().rect.h >= 8);
                    if rows < 10 || placement == Placement::Page {
                        assert!(scene.overlay.is_none());
                    }
                }
                s.send(Intent::Back).unwrap();
            }
            s.show_splash(Splash::new("加载中").progress(200)).unwrap();
            let startup = ui.render_at(&s, m, t);
            bounds(startup);
            assert!(startup.region("loading").unwrap().label.ends_with("100%"));
        }
    }
}

fn opening() -> Splash {
    Splash::new("欢迎")
        .status("准备资源")
        .interval(100)
        .art(Art {
            frames: &["A", "AB", "ABC"],
        })
}

#[test]
fn opening_gives_priority_to_readable_text_and_touch_before_art() {
    let mut s = form();
    let mut ui = Surface::default();
    let name = "远山档案整理";
    let message = "载入本机记录，稍后自动完成";
    s.show_splash(
        Splash::new(name)
            .status(message)
            .art(Art {
                frames: &["WIDE SCREEN LANDSCAPE ART"],
            })
            .compact_art(Art { frames: &["SMALL"] }),
    )
    .unwrap();
    let still = FrameTime::at(1).reduced(true);
    let wide = ui.render_at(&s, Metrics::pointer(110, 30), still);
    assert!(
        wide.all_ink()
            .any(|i| i.text == "WIDE SCREEN LANDSCAPE ART")
    );
    let compact = ui.render_at(&s, Metrics::touch(19, 18), still);
    bounds(compact);
    assert!(compact.all_ink().any(|i| i.text == "SMALL"));
    assert_eq!(compact.region("loading").unwrap().rect.h, 2);
    let tiny = ui.render_at(
        &s,
        Metrics {
            cols: 12,
            rows: 6,
            min_w: 6,
            min_h: 4,
        },
        still,
    );
    bounds(tiny);
    assert!(tiny.layers.is_empty());
    assert_eq!(tiny.region("title").unwrap().label, name);
    assert_eq!(tiny.region("loading").unwrap().label, message);
    assert_eq!(tiny.region("back").unwrap().rect.h, 4);
    assert_eq!(tiny.rows, 6);
}

#[test]
fn startup_ticks_paint_only_and_can_be_skipped_without_cancelling_work() {
    let mut s = form();
    let token = s
        .startup(opening(), Background::new("加载", || Update::Progress(30)))
        .unwrap();
    s.load_initial(s.document()).unwrap();
    assert!(token.is_current(&s));
    let mut ui = Surface::default();
    let m = Metrics::touch(38, 24);
    let first = ui.render_at(&s, m, FrameTime::at(500));
    assert_eq!(first.focus, "back");
    assert_eq!(first.scope, "splash");
    assert!(first.all_ink().any(|i| i.text == "A"));
    assert_eq!(first.next_ms, Some(100));
    let v = first.version;
    let patch = ui.animate(&s, v, m, FrameTime::at(600)).unwrap();
    assert!(patch.layers[0].ink.iter().any(|i| i.text == "AB"));
    s.advance(token.ticket()).unwrap();
    let progress = ui.render_at(&s, m, FrameTime::at(650));
    assert!(progress.region("loading").unwrap().label.contains("30%"));
    let poster = ui.render_at(&s, m, FrameTime::at(660).reduced(true));
    assert_eq!(poster.next_ms, None);
    assert!(poster.all_ink().any(|i| i.text == "ABC"));
    let v = poster.version;
    ui.dispatch(&mut s, Event::new(v, "back")).unwrap();
    assert!(!s.splash_visible());
    assert!(token.is_current(&s));
    s.open_popup(Popup::new("后续操作")).unwrap();
    token.report(&mut s, Update::Done("就绪".into())).unwrap();
    assert_eq!(s.dialog().unwrap().title, "后续操作");
}

#[test]
fn startup_ends_on_success_failure_and_cancellation_and_load_invalidates_tickets() {
    for outcome in 0..4 {
        let mut s = form();
        let token = s
            .startup(
                opening(),
                Background::new("加载", || Update::Done("成功".into())),
            )
            .unwrap();
        match outcome {
            0 => s.advance(token.ticket()).unwrap(),
            1 => token.report(&mut s, Update::Failed("失败".into())).unwrap(),
            2 => s.cancel(&token).unwrap(),
            _ => s.load(s.document()).unwrap(),
        }
        assert!(!s.splash_visible());
        assert!(s.dialog().is_none());
        assert!(s.progress().is_none());
        assert!(!token.is_current(&s));
        assert_eq!(s.notice().error, outcome == 1);
    }
}

#[test]
fn flash_expiry_is_independent_of_frame_rate_focus_and_motion() {
    let mut s = form();
    s.notify("未填写名称", true);
    let mut ui = Surface::default();
    let m = Metrics::pointer(120, 30);
    let page = ui.render_at(&s, m, FrameTime::at(3));
    let original_version = page.version;
    let nodes = page.nodes.clone();
    let toast = Toast::success("保存成功").group("saved").duration(1000);
    s.toast(toast.clone());
    let one = ui.render_at(&s, m, FrameTime::at(10));
    assert_eq!(one.version, original_version);
    assert_eq!(one.nodes, nodes);
    assert!(one.status_error && !one.notice.error);
    assert!(one.region("status").unwrap().label.contains("未填写"));
    assert_eq!(one.flash().unwrap().remaining_ms, 1000);
    let two = ui.render_at(&s, m, FrameTime::at(110).reduced(true));
    assert_eq!(two.flash().unwrap().remaining_ms, 900);
    assert_eq!(two.next_ms, None);
    ui.invalidate();
    let three = ui.render_at(&s, Metrics::touch(40, 26), FrameTime::at(310));
    assert_eq!(three.flash().unwrap().remaining_ms, 700);
    s.toast(toast.clone());
    let grouped = ui.render_at(&s, m, FrameTime::at(410));
    assert!(
        grouped
            .flash()
            .unwrap()
            .ink
            .iter()
            .map(|i| i.text.as_str())
            .collect::<String>()
            .contains("×2")
    );
    assert_eq!(grouped.flash().unwrap().remaining_ms, 1000);
    let version = grouped.version;
    let published = grouped.notice.serial;
    let expired = ui.render_at(&s, m, FrameTime::at(1410));
    assert!(expired.flash().is_none());
    assert_eq!(expired.notice.text, s.status().text);
    assert_eq!(expired.notice.serial, published);
    assert_eq!(version, expired.version);
    s.refresh_view();
    assert!(ui.render_at(&s, m, FrameTime::at(1500)).flash().is_none());
    s.toast(toast.persistent().at(Dock::BottomLeft));
    let pinned = ui.render_at(&s, m, FrameTime::at(1800));
    assert_eq!(pinned.flash().unwrap().remaining_ms, 0);
    assert!(
        !pinned
            .flash()
            .unwrap()
            .ink
            .iter()
            .map(|i| i.text.as_str())
            .collect::<String>()
            .contains("×2")
    );
    assert!(
        ui.render_at(&s, m, FrameTime::at(100_000))
            .flash()
            .is_some()
    );
    s.clear_toast();
    assert_eq!(s.notice().text, "未填写名称");
    assert!(
        ui.render_at(&s, m, FrameTime::at(100_001))
            .flash()
            .is_none()
    );
}

#[test]
fn returning_from_a_modal_does_not_announce_an_old_banner_or_status_again() {
    let mut s = form();
    let mut ui = Surface::default();
    let m = Metrics::pointer(90, 24);
    s.notify("检查输入", true);
    s.toast(Toast::success("已经保存").duration(500));
    let serial = ui.render_at(&s, m, FrameTime::at(1)).notice.serial;
    for now in [50, 520] {
        s.open_popup(Popup::new("查看详情")).unwrap();
        let panel = ui.render_at(&s, m, FrameTime::at(now));
        assert_eq!(panel.notice.serial, serial);
        assert!(panel.flash().is_none());
        let close = Event::new(panel.version, "key:back");
        ui.dispatch(&mut s, close).unwrap();
        let restored = ui.render_at(&s, m, FrameTime::at(now + 1));
        assert_eq!(restored.notice.serial, serial);
        assert_eq!(restored.flash().is_some(), now < 500);
    }
    s.open_popup(Popup::new("查看详情")).unwrap();
    s.toast(Toast::info("新通知"));
    let deferred = ui.render_at(&s, m, FrameTime::at(600));
    assert_eq!(deferred.notice.serial, serial);
    let close = Event::new(deferred.version, "key:back");
    ui.dispatch(&mut s, close).unwrap();
    let fresh = ui.render_at(&s, m, FrameTime::at(601));
    assert_ne!(fresh.notice.serial, serial);
    assert_eq!(fresh.notice.text, "新通知");
    assert_eq!(fresh.flash().unwrap().remaining_ms, 3000);
}

#[test]
fn receiving_a_banner_during_a_gesture_or_dialog_does_not_replace_its_target() {
    let mut s = form();
    let mut ui = Surface::default();
    let m = Metrics::pointer(80, 28);
    let before = ui.render_at(&s, m, FrameTime::at(0));
    let press = Event::new(before.version, "field:format");
    let version = before.version;
    s.toast(Toast::info("更新成功"));
    assert!(ui.animate(&s, version, m, FrameTime::at(1)).is_none());
    ui.dispatch(&mut s, press).unwrap();
    let choice = ui.render_at(&s, m, FrameTime::at(2));
    assert_eq!(choice.scope, "choose");
    let v = choice.version;
    let old = choice.notice.serial;
    s.toast(Toast::error("未能连接").duration(500));
    let still = ui.render_at(&s, m, FrameTime::at(1000));
    assert!(still.flash().is_none());
    assert_eq!(still.notice.serial, old);
    ui.dispatch(&mut s, Event::new(v, "back")).unwrap();
    let shown = ui.render_at(&s, m, FrameTime::at(1010));
    assert_eq!(shown.flash().unwrap().remaining_ms, 500);
    assert!(shown.notice.error);
    assert!(!shown.status_error);
    assert_ne!(shown.notice.serial, old);
    assert_eq!(shown.focus, "field:format");
    let expired = ui.render_at(&s, m, FrameTime::at(1510));
    assert!(expired.flash().is_none());
    assert!(!expired.notice.error);
    let serial = expired.notice.serial;
    s.notify("状态", false);
    assert_ne!(s.notice().serial, serial);
}

#[cfg(feature = "motion")]
#[test]
fn popup_fades_preserve_the_final_frame_and_focus_and_skip_fullscreen_fallback() {
    use cellweft_core::grid::TransitionKind;
    for m in [
        Metrics::pointer(100, 32),
        Metrics::touch(38, 24),
        Metrics::touch(25, 6),
    ] {
        let mut s = form().transitions(Transitions::default());
        let mut surface = Surface::default();
        let v = surface.render_at(&s, m, FrameTime::at(1)).version;
        surface
            .dispatch(&mut s, Event::new(v, "field:format"))
            .unwrap();
        let panel = surface.render_at(&s, m, FrameTime::at(20));
        let Some(frame) = &panel.overlay else {
            assert!(panel.transition().is_none());
            assert_eq!(m.rows, 6);
            continue;
        };
        let rect = frame.rect;
        let open = panel.transition().unwrap();
        assert_eq!(open.kind, TransitionKind::Open);
        assert_eq!(open.duration_ms, 140);
        assert_eq!(open.sample(90).unwrap().progress, 0.75);
        assert_eq!(open.panel, Some(rect));
        assert!(!open.sample(21).unwrap().outgoing);
        assert_eq!(panel.focus, "pick:0");
        let v = panel.version;
        assert_eq!(
            surface
                .render_at(&s, m, FrameTime::at(90))
                .overlay
                .as_ref()
                .unwrap()
                .rect,
            rect
        );
        surface.dispatch(&mut s, Event::new(v, "back")).unwrap();
        let main = surface.render_at(&s, m, FrameTime::at(95));
        let close = main.transition().unwrap();
        assert_eq!(close.kind, TransitionKind::Close);
        assert_eq!(close.duration_ms, 85);
        let sum = open.sample(95).unwrap().progress + close.sample(95).unwrap().progress;
        assert!((sum - 1.).abs() < 0.02);
        assert_eq!(close.panel, Some(rect));
        assert_eq!(main.focus, "field:format");
    }
}
