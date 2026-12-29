#![cfg(all(feature = "motion", not(target_arch = "wasm32")))]
use cellweft::{
    grid::{Grid, Input},
    prelude::*,
    surface::{FrameTime, Metrics, Surface},
};
use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};

fn app() -> Session {
    Session::pages(
        "dock",
        [
            Page::new(
                "first",
                "首页",
                stack(blocks![lead("A第一页"), link("go", "进入", "second")]),
            ),
            Page::new(
                "second",
                "报告",
                stack(blocks![lead("B第二页"), link("yes", "确定", "first")]),
            ),
        ],
    )
    .unwrap()
    .chrome(Chrome::minimal())
    .transitions(Transitions::default())
}

fn draw(grid: &mut Grid, s: &Session, input: &Input, time: FrameTime, cols: u16) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(cols, 28)).unwrap();
    term.draw(|f| grid.draw_at(f, s, input, time)).unwrap();
    term.backend().buffer().clone()
}
fn text(buf: &Buffer) -> String {
    buf.content
        .iter()
        .map(|c| c.symbol())
        .collect::<String>()
        .replace(' ', "")
}

struct Mark;
impl Widget for Mark {
    fn measure(&self, _: &Context<'_>) -> usize {
        2
    }
    fn draw(&self, _: &Context<'_>, p: &mut Painter<'_>) {
        p.wordmark(0, "▛港▜\n▙口▟");
    }
}

fn welcome() -> Session {
    Session::page(
        "dock",
        "首页",
        stack(blocks![
            widget(Mark),
            prompt("q", "查找", "", 80),
            button("ok", "确认")
        ]),
    )
    .unwrap()
    .chrome(Chrome::minimal())
    .entrance(408)
}

#[test]
fn entrance_lands_on_the_real_mark_before_revealing_the_live_page() {
    let s = welcome();
    let mut grid = Grid::default();
    let input = Input::default();
    let at = |ms: u64| FrameTime::at(2000 + ms);
    let background = draw(&mut grid, &s, &input, at(0), 72);
    assert_eq!(text(&background), "");
    assert!(
        background
            .content
            .iter()
            .all(|c| c.bg == background[(0, 0)].bg)
    );
    let light = draw(&mut grid, &s, &input, at(51), 72);
    let first = draw(&mut grid, &s, &input, at(102), 72);
    assert_eq!(text(&first), "▛港▜▙口▟");
    assert_eq!(first[(34, 13)].symbol(), "▛");
    assert_eq!(text(&light), text(&first));
    assert_eq!(light[(34, 13)].symbol(), "▛");
    assert_ne!(light[(34, 13)].fg, first[(34, 13)].fg);
    assert_ne!(light[(34, 13)].fg, background[(34, 13)].bg);
    assert_eq!(grid.next_ms(), Some(17));
    let halfway = draw(&mut grid, &s, &input, at(187), 72);
    assert_eq!(text(&halfway), text(&first));
    let find = |buf: &Buffer| buf.content.iter().position(|c| c.symbol() == "▛").unwrap();
    let landing = draw(&mut grid, &s, &input, at(272), 72);
    assert_eq!(text(&landing), text(&first));
    let reveal = draw(&mut grid, &s, &input, at(340), 72);
    let ready = draw(&mut grid, &s, &input, at(408), 72);
    assert_eq!(find(&landing), find(&ready));
    assert!(find(&first) > find(&halfway) && find(&halfway) > find(&ready));
    assert_eq!(text(&reveal), text(&ready));
    assert_eq!(reveal.content[find(&ready)], ready.content[find(&ready)]);
    assert_ne!(reveal, ready);
    assert!(text(&ready).contains("查找"));
    assert_eq!(grid.next_ms(), None);
    assert_eq!(
        ready,
        draw(&mut Grid::default(), &s, &input, at(0).reduced(true), 72)
    );
    grid.suspend();
    assert_eq!(ready, draw(&mut grid, &s, &input, at(430), 72));
}

#[test]
fn block_wordmarks_can_move_by_half_a_row_without_losing_pixels() {
    struct Blocks;
    impl Widget for Blocks {
        fn measure(&self, _: &Context<'_>) -> usize {
            1
        }
        fn draw(&self, _: &Context<'_>, p: &mut Painter<'_>) {
            p.wordmark(0, "█▀▄");
        }
    }
    let s = Session::page(
        "dock",
        "首页",
        stack(blocks![widget(Blocks), button("ok", "确认")]),
    )
    .unwrap()
    .chrome(Chrome::minimal())
    .entrance(408);
    let mut grid = Grid::default();
    let input = Input::default();
    draw(&mut grid, &s, &input, FrameTime::at(0), 72);
    let mut half_step = false;
    for ms in (102..=272).step_by(5) {
        let buf = draw(&mut grid, &s, &input, FrameTime::at(ms), 72);
        if text(&buf) != "█▀▄" {
            assert_eq!(text(&buf), "▄▄▀▀");
            let first = buf.content.iter().position(|c| c.symbol() == "▄").unwrap();
            assert_eq!(buf.content[first + 72].symbol(), "▀");
            assert_eq!(buf.content[first + 74].symbol(), "▀");
            half_step = true;
        }
    }
    assert!(half_step);
}

#[test]
fn entrance_keeps_its_deadline_on_refresh_but_yields_to_resize_and_errors() {
    let mut s = welcome();
    let mut grid = Grid::default();
    let input = Input::default();
    let mut reference = Grid::default();
    let at = |ms: u64| FrameTime::at(500 + ms);
    draw(&mut grid, &s, &input, at(0), 72);
    draw(&mut reference, &s, &input, at(0), 72);
    let mid = draw(&mut reference, &s, &input, at(187), 72);
    s.refresh_view();
    assert_eq!(draw(&mut grid, &s, &input, at(187), 72), mid);
    s.refresh_view();
    draw(&mut grid, &s, &input, at(398), 72);
    assert_eq!(grid.next_ms(), Some(10));
    draw(&mut grid, &s, &input, at(408), 72);
    assert_eq!(grid.next_ms(), None);

    let narrow = draw(&mut reference, &s, &input, at(215), 36);
    assert!(text(&narrow).contains("查找"));
    assert_eq!(reference.next_ms(), None);
    let mut grid = Grid::default();
    draw(&mut grid, &s, &input, at(0), 72);
    s.notify("连接失败", true);
    let failed = draw(&mut grid, &s, &input, at(68), 72);
    assert!(text(&failed).contains("连接失败"));
    assert_eq!(grid.next_ms(), None);
}

#[test]
fn entrance_never_swallows_the_first_key_or_tap() {
    use cellweft::grid::Key;
    for touch in [false, true] {
        let mut s = welcome();
        let mut grid = if touch {
            Grid::touch()
        } else {
            Grid::default()
        };
        let mut input = Input::default();
        let start = draw(&mut grid, &s, &input, FrameTime::at(0), 36);
        assert!(!text(&start).contains("查找"));
        if touch {
            let mut surface = Surface::default();
            let scene = surface.terminal_at(&s, Metrics::touch(36, 28), FrameTime::at(0));
            let pos = scene.region("field:q").unwrap().rect;
            grid.touch_start(pos.x, pos.y as u16);
            grid.touch_end(pos.x, pos.y as u16, &mut s, &mut input)
                .unwrap();
        } else {
            grid.key(&mut s, &mut input, Key::Enter).unwrap();
        }
        grid.key(&mut s, &mut input, Key::Char('海')).unwrap();
        let edit = draw(&mut grid, &s, &input, FrameTime::at(16), 36);
        assert!(text(&edit).contains("海"));
        assert!(text(&edit).contains("确认"));
        assert_eq!(grid.next_ms(), None);
    }
}

#[test]
fn entrance_is_opt_in_once_per_surface_without_animation_rpcs() {
    let mut surface = Surface::default();
    let mut s = app().chrome(Chrome::bare()).brand("Docks").entrance(408);
    let m = Metrics::touch(36, 24);
    let page = surface.render_at(&s, m, FrameTime::at(100));
    let cue = page.entrance().unwrap();
    assert_eq!(cue.label.as_deref(), Some("DOCKS"));
    let at = |ms: u64| cue.sample(100 + ms).unwrap();
    assert_eq!(at(0).label_opacity, 0.);
    assert!((at(17).label_opacity - 2. / 27.).abs() < 1e-6);
    assert_eq!(at(51).label_opacity, 0.5);
    assert_eq!(at(102).label_opacity, 1.);
    assert_eq!(at(102).travel, 0.);
    assert_eq!(at(187).travel, 0.6875);
    assert_eq!(at(272).travel, 1.);
    assert_eq!(at(272).label_opacity, 0.);
    assert_eq!(at(272).reveal, 0.);
    assert_eq!(at(340).reveal, 0.75);
    assert!(cue.sample(508).is_none());
    assert_eq!(page.next_ms, None);
    assert!(!page.animated);
    assert!(page.transition().is_none());
    let again = surface.render_at(&s, m, FrameTime::at(110));
    assert!(again.entrance().is_none());
    s.send(Intent::push("second")).unwrap();
    let second = surface.render_at(&s, m, FrameTime::at(600));
    assert!(second.entrance().is_none());
    assert!(second.transition().is_some());
    s.send(Intent::Back).unwrap();
    assert!(
        surface
            .render_at(&s, m, FrameTime::at(900))
            .entrance()
            .is_none()
    );
    for reduce in [true, false] {
        let mut fresh = Surface::default();
        let start = FrameTime::at(100).reduced(reduce);
        let scene = fresh.render_at(&s, m, start);
        assert_eq!(scene.entrance().is_some(), !reduce);
        fresh.invalidate();
        assert!(
            fresh
                .render_at(&s, m, FrameTime::at(200))
                .entrance()
                .is_none()
        );
    }
    assert!(Surface::default().render(&s, m, 0).entrance().is_none());
    assert!(
        Surface::default()
            .window_at(&s, m, FrameTime::at(0))
            .entrance()
            .is_none()
    );
    assert!(
        Surface::default()
            .render_at(&app(), m, FrameTime::at(0))
            .entrance()
            .is_none()
    );
}

#[test]
fn header_on_a_returning_workspace_supplies_the_exact_mark() {
    let s = app().brand("Docks").entrance(408);
    let mut grid = Grid::touch();
    let input = Input::default();
    let bg = draw(&mut grid, &s, &input, FrameTime::at(100), 94);
    assert_eq!(text(&bg), "");
    let first = draw(&mut grid, &s, &input, FrameTime::at(202), 94);
    assert_eq!(text(&first), "DOCKS");
    let landing = draw(&mut grid, &s, &input, FrameTime::at(372), 94);
    assert_eq!(text(&landing), "DOCKS");
    let ready = draw(&mut grid, &s, &input, FrameTime::at(508), 94);
    for (at, cell) in landing.content.iter().enumerate() {
        if cell.symbol() != " " {
            assert_eq!(cell, &ready.content[at]);
        }
    }
}

#[test]
fn complete_rows_swap_in_the_dark_then_sleep_and_reenable_touch() {
    let mut s = app();
    let mut grid = Grid::touch();
    let mut input = Input::default();
    let first = draw(&mut grid, &s, &input, FrameTime::at(0), 72);
    assert_eq!(grid.next_ms(), None);
    s.send(Intent::push("second")).unwrap();
    grid.invalidate();
    let start = draw(&mut grid, &s, &input, FrameTime::at(10), 72);
    assert_eq!(start, first);
    assert_eq!(grid.next_ms(), Some(17));
    let mut surface = Surface::default();
    let target = surface
        .terminal_at(&s, Metrics::touch(72, 28), FrameTime::at(10))
        .region("field:yes")
        .unwrap()
        .rect;
    let (x, y) = (target.x, target.y as u16);
    grid.click(grid.generation(), x, y, &mut s, &mut input)
        .unwrap();
    assert_eq!(s.page_id(), "second");
    let dim = draw(&mut grid, &s, &input, FrameTime::at(78), 72);
    assert_eq!(text(&dim), text(&first));
    assert_ne!(dim, first);
    grid.touch_start(x, y);
    let middle = draw(&mut grid, &s, &input, FrameTime::at(146), 72);
    assert!(text(&middle).contains("B第二页"));
    grid.touch_end(x, y, &mut s, &mut input).unwrap();
    assert_eq!(s.page_id(), "second");
    let bright = draw(&mut grid, &s, &input, FrameTime::at(282), 72);
    assert_ne!(bright, middle);
    assert_eq!(text(&bright), text(&middle));
    assert_eq!(grid.next_ms(), None);
    assert_eq!(
        bright,
        draw(&mut Grid::touch(), &s, &input, FrameTime::at(0), 72)
    );
    grid.click(grid.generation(), x, y, &mut s, &mut input)
        .unwrap();
    assert_eq!(s.page_id(), "first");
}

#[test]
fn rapid_back_is_continuous_resize_and_reduced_motion_discard_old_pixels() {
    let mut s = app();
    let mut grid = Grid::default();
    let input = Input::default();
    let first = draw(&mut grid, &s, &input, FrameTime::at(0), 82);
    s.send(Intent::push("second")).unwrap();
    draw(&mut grid, &s, &input, FrameTime::at(10), 82);
    let half = draw(&mut grid, &s, &input, FrameTime::at(78), 82);
    s.send(Intent::Back).unwrap();
    assert_eq!(draw(&mut grid, &s, &input, FrameTime::at(78), 82), half);
    assert_eq!(draw(&mut grid, &s, &input, FrameTime::at(146), 82), first);
    s.send(Intent::Forward).unwrap();
    draw(&mut grid, &s, &input, FrameTime::at(160), 82);
    let resized = draw(&mut grid, &s, &input, FrameTime::at(170), 48);
    assert!(text(&resized).contains("B第二页"));
    assert_eq!(grid.next_ms(), None);
    s.send(Intent::Back).unwrap();
    let plain = draw(&mut grid, &s, &input, FrameTime::at(180).reduced(true), 48);
    assert!(text(&plain).contains("A第一页"));
    assert_eq!(grid.next_ms(), None);
}

#[test]
#[cfg(feature = "overlays")]
fn popup_text_and_touch_targets_are_live_from_its_first_frame() {
    use cellweft::grid::Key;
    let mut s = Session::new(
        "test",
        "格式",
        vec![Field::choice(
            "format",
            "格式",
            "a",
            [("a", "EPUB"), ("b", "TXT")],
        )],
    )
    .unwrap()
    .overlays(OverlayStyle::default())
    .transitions(Transitions::default());
    let mut g = Grid::touch();
    let mut i = Input::default();
    draw(&mut g, &s, &i, FrameTime::at(0), 40);
    g.key(&mut s, &mut i, Key::Enter).unwrap();
    let start = draw(&mut g, &s, &i, FrameTime::at(50), 40);
    assert_eq!(g.next_ms(), Some(17));
    let end = draw(&mut g, &s, &i, FrameTime::at(190), 40);
    assert_ne!(start, end);
    assert_eq!(text(&start), text(&end));
    assert!(text(&end).contains("TXT"));
    assert_eq!(g.next_ms(), None);
    g.key(&mut s, &mut i, Key::Escape).unwrap();
    draw(&mut g, &s, &i, FrameTime::at(200), 40);
    assert_eq!(g.next_ms(), Some(17));
    draw(&mut g, &s, &i, FrameTime::at(285), 40);
    assert_eq!(g.next_ms(), None);
    assert_eq!(s.form().focus_id(), Some("format"));
}
