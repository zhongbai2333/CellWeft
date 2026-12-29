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
    assert_eq!(grid.next_ms(), Some(34));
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
    assert_eq!(g.next_ms(), Some(34));
    let end = draw(&mut g, &s, &i, FrameTime::at(190), 40);
    assert_ne!(start, end);
    assert_eq!(text(&start), text(&end));
    assert!(text(&end).contains("TXT"));
    assert_eq!(g.next_ms(), None);
    g.key(&mut s, &mut i, Key::Escape).unwrap();
    draw(&mut g, &s, &i, FrameTime::at(200), 40);
    assert_eq!(g.next_ms(), Some(34));
    draw(&mut g, &s, &i, FrameTime::at(285), 40);
    assert_eq!(g.next_ms(), None);
    assert_eq!(s.form().focus_id(), Some("format"));
}
