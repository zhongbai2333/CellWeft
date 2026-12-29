#![cfg(all(feature = "components", not(target_arch = "wasm32")))]

use cellweft::{
    grid::{Grid, Input, Key},
    prelude::*,
    surface::FrameTime,
};
use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, layout::Position};

fn draw(g: &mut Grid, s: &Session, i: &Input, cols: u16) -> (Buffer, Position) {
    let mut t = Terminal::new(TestBackend::new(cols, 30)).unwrap();
    t.draw(|f| g.draw_at(f, s, i, FrameTime::at(100))).unwrap();
    let cursor = t.get_cursor_position().unwrap();
    (t.backend().buffer().clone(), cursor)
}

fn locate(buf: &Buffer, token: &str) -> (u16, u16) {
    let offset = buf
        .content
        .iter()
        .position(|c| c.symbol() == token)
        .expect(token);
    buf.pos_of(offset)
}

#[test]
fn editing_replaces_only_the_prompt_not_its_frame_or_touch_surface() {
    for (cols, touch) in [(24, true), (40, true), (92, false)] {
        let mut app = Session::page(
            "search",
            "查找",
            stack(blocks![
                prompt("q", "书名、作者、书号或分享链接", "", 200),
                primary("find", "查找")
            ]),
        )
        .unwrap()
        .chrome(Chrome::minimal())
        .style(Style::default().control_padding(2))
        .field_cues(
            "q",
            Cues {
                editor: ['{', '}'],
                ..Cues::default()
            },
        );
        let mut grid = if touch {
            Grid::touch()
        } else {
            Grid::default()
        };
        let mut input = Input::default();
        let (idle, _) = draw(&mut grid, &app, &input, cols);
        let focus = locate(&idle, ">");
        let left = locate(&idle, "{");
        let right = locate(&idle, "}");
        let x = locate(&idle, "书").0;
        grid.key(&mut app, &mut input, Key::Enter).unwrap();
        let (empty, cursor) = draw(&mut grid, &app, &input, cols);
        assert_eq!((cursor.x, cursor.y), (x, left.1));
        for pos in [focus, left, right] {
            assert_eq!(idle[pos], empty[pos]);
        }
        assert_eq!(empty[(x, left.1)].bg, idle[left].bg);
        assert!(
            !empty
                .content
                .iter()
                .any(|c| matches!(c.symbol(), "书" | "享" | "接"))
        );
        grid.key(&mut app, &mut input, Key::Paste("海A9".into()))
            .unwrap();
        let (typed, cursor) = draw(&mut grid, &app, &input, cols);
        assert_eq!(locate(&typed, "海"), (x, left.1));
        assert_eq!(cursor.x, x + 4);
        for pos in [focus, left, right] {
            assert_eq!(idle[pos], typed[pos]);
        }
        grid.click(grid.generation(), x + 2, left.1, &mut app, &mut input)
            .unwrap();
        grid.key(&mut app, &mut input, Key::Char('!')).unwrap();
        assert_eq!(input.editing().unwrap().1.text(), "海!A9");
        grid.key(&mut app, &mut input, Key::Paste("長a".repeat(45)))
            .unwrap();
        let (long, cursor) = draw(&mut grid, &app, &input, cols);
        assert!(cursor.x >= x && cursor.x < right.0);
        for pos in [focus, left, right] {
            assert_eq!(idle[pos], long[pos]);
        }
        grid.key(&mut app, &mut input, Key::Escape).unwrap();
        let (canceled, _) = draw(&mut grid, &app, &input, cols);
        assert_eq!(locate(&canceled, "书"), locate(&idle, "书"));
    }
}

#[test]
fn stacked_fields_keep_labels_and_stepper_keys_when_typing() {
    let mut app = Session::page(
        "settings",
        "设置",
        stack(blocks![
            Field::text("label", "设置保存位置和文件夹", "旧值", 100),
            Field::stepper("gap", "间距", 15, 0, 99, "px")
        ]),
    )
    .unwrap()
    .chrome(Chrome::minimal())
    .field_cues(
        "gap",
        Cues {
            editor: ['{', '}'],
            ..Cues::default()
        },
    );
    let mut grid = Grid::touch();
    let mut input = Input::default();
    let (old, _) = draw(&mut grid, &app, &input, 26);
    let label = locate(&old, "置");
    let text = locate(&old, "旧");
    assert!(label.1 < text.1);
    for key in [Key::Enter, Key::Ctrl('a'), Key::Paste("新A".into())] {
        grid.key(&mut app, &mut input, key).unwrap();
    }
    let (draft, cursor) = draw(&mut grid, &app, &input, 26);
    assert_eq!(locate(&draft, "新"), text);
    assert_eq!(draft[label], old[label]);
    assert_eq!((cursor.x, cursor.y), (text.0 + 3, text.1));
    grid.key(&mut app, &mut input, Key::Tab).unwrap();
    let (number, _) = draw(&mut grid, &app, &input, 38);
    grid.key(&mut app, &mut input, Key::Enter).unwrap();
    grid.key(&mut app, &mut input, Key::Paste("24".into()))
        .unwrap();
    let (draft, cursor) = draw(&mut grid, &app, &input, 38);
    for symbol in [">", "间", "{", "}", "+", "p", "x"] {
        let p = locate(&number, symbol);
        assert_eq!(draft[p].symbol(), symbol);
    }
    assert!(cursor.x < locate(&number, "}").0);
    grid.key(&mut app, &mut input, Key::Enter).unwrap();
    assert_eq!(app.form().values()["gap"], Value::Number(24));
}

#[test]
fn resize_keeps_an_active_draft_inside_the_new_frame() {
    let mut app = Session::page(
        "entry",
        "保存",
        stack(blocks![prompt("path", "保存位置", "旧值", 128)]),
    )
    .unwrap()
    .chrome(Chrome::minimal())
    .cues(Cues::ascii());
    let mut grid = Grid::default();
    let mut input = Input::default();
    let value = "甲a乙7".repeat(16);
    for key in [Key::Enter, Key::Ctrl('a'), Key::Paste(value.clone())] {
        grid.key(&mut app, &mut input, key).unwrap();
    }
    for width in [96, 24, 36, 160] {
        let (buf, cursor) = draw(&mut grid, &app, &input, width);
        let (left, y) = locate(&buf, "|");
        let right = (left + 1..width)
            .find(|x| buf[(*x, y)].symbol() == "|")
            .unwrap();
        assert!(left < cursor.x && cursor.x < right);
        assert_eq!(buf[(cursor.x - 1, y)].symbol(), "7");
        assert_eq!(cursor.y, y);
        assert_eq!(input.editing().unwrap().1.text(), value);
    }
    grid.key(&mut app, &mut input, Key::Enter).unwrap();
    assert_eq!(app.form().values()["path"], Value::Text(value));
}

#[cfg(feature = "widgets")]
#[test]
fn a_direct_entry_widget_edits_only_its_active_part() {
    let mut app = Session::page("jump", "跳转", pagination("p", "页码", 1, 99))
        .unwrap()
        .chrome(Chrome::minimal());
    let mut grid = Grid::default();
    let mut input = Input::default();
    let (idle, _) = draw(&mut grid, &app, &input, 52);
    grid.key(&mut app, &mut input, Key::Enter).unwrap();
    grid.key(&mut app, &mut input, Key::Paste("42".into()))
        .unwrap();
    let (active, cursor) = draw(&mut grid, &app, &input, 52);
    for token in ["上", "下", ">", "│"] {
        let pos = locate(&idle, token);
        assert_eq!(idle[pos], active[pos]);
    }
    let (x, y) = locate(&active, "4");
    assert_eq!((cursor.x, cursor.y), (x + 2, y));
    grid.key(&mut app, &mut input, Key::Enter).unwrap();
    assert_eq!(
        app.form().get("p").unwrap().control.value(),
        Some(Value::Number(42))
    );
}
