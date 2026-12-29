#![cfg(all(feature = "overlays", not(target_arch = "wasm32")))]
use cellweft::{
    grid::{Grid, Input, Key},
    linear,
    prelude::*,
    storage::Store,
    surface::FrameTime,
};
use ratatui::{Terminal, backend::TestBackend};

fn app() -> Session {
    Session::new("note", "本地笔记", vec![Field::button("open", "打开文件")])
        .unwrap()
        .overlays(OverlayStyle::default())
        .on_button(|id, _| match id {
            "open" => Response::Popup(
                Popup::new("文件操作")
                    .body("当前内容仍在草稿中。")
                    .action("保留", Intent::Back)
                    .command("保存", "apply"),
            ),
            "apply" => Response::Toast(Toast::success("保存成功").duration(800)),
            _ => unreachable!(),
        })
}

#[test]
fn linear_reads_actions_and_one_complete_notice_without_art() {
    let mut s = app();
    let mut store = Store::default();
    s.show_splash(Splash::new("笔记").status("读入草稿").art(Art {
        frames: &["DECORATION"],
    }))
    .unwrap();
    let initial = linear::describe(&s);
    assert!(initial.contains("读入草稿") && initial.contains("先进入"));
    assert!(!initial.contains("DECORATION"));
    let mut log = Vec::new();
    for line in ["back", "run", "list", "2"] {
        assert!(!linear::handle(&mut s, &mut store, line, &mut log).unwrap());
    }
    let log = String::from_utf8(log).unwrap();
    assert!(log.contains("当前内容") && log.contains("2，保存"), "{log}");
    assert_eq!(log.matches("保存成功").count(), 1);
    assert!(!log.contains('\u{1b}'));
    assert_eq!(s.form().focus_id(), Some("open"));
}

#[test]
fn tty_ignores_backdrop_clicks_and_wakes_for_expiry_in_reduced_motion() {
    let mut s = app();
    let mut grid = Grid::default();
    let mut input = Input::default();
    let mut terminal = Terminal::new(TestBackend::new(98, 28)).unwrap();
    let mut draw = |g: &mut Grid, s: &Session, i: &Input, ms| {
        terminal
            .draw(|f| g.draw_at(f, s, i, FrameTime::at(ms).reduced(true)))
            .unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect::<String>()
    };
    let home = draw(&mut grid, &s, &input, 0);
    let stale = grid.generation();
    grid.key(&mut s, &mut input, Key::Enter).unwrap();
    let panel = draw(&mut grid, &s, &input, 10);
    assert!(panel.contains("文") && panel.contains("─") && panel != home);
    assert_eq!(
        grid.click(stale, 5, 2, &mut s, &mut input),
        Err(Reject::Stale)
    );
    grid.click(grid.generation(), 5, 2, &mut s, &mut input)
        .unwrap();
    assert!(s.dialog().is_some());
    for key in [Key::Down, Key::Enter] {
        grid.key(&mut s, &mut input, key).unwrap();
    }
    assert!(draw(&mut grid, &s, &input, 100).contains('✓'));
    assert_eq!(grid.next_ms(), Some(800));
    assert!(draw(&mut grid, &s, &input, 899).contains('✓'));
    assert_eq!(grid.next_ms(), Some(1));
    let after = draw(&mut grid, &s, &input, 900);
    assert_eq!(after, home);
    assert_eq!(grid.next_ms(), None);
}

#[test]
fn short_terminals_can_read_both_ends_of_a_confirmation_before_returning() {
    for mut grid in [Grid::default(), Grid::touch()] {
        let mut s = app();
        let mut input = Input::default();
        let mut terminal = Terminal::new(TestBackend::new(24, 6)).unwrap();
        s.open_popup(
            Popup::new("检查")
                .body("FIRST\n02\n03\n04\n05\n06\n07\n08\n09\nLAST")
                .action("保留", Intent::Back)
                .command("写入", "apply"),
        )
        .unwrap();
        let mut draw = |g: &mut Grid, s: &Session, i: &Input| {
            terminal
                .draw(|f| g.draw_at(f, s, i, FrameTime::at(0)))
                .unwrap();
            terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|c| c.symbol())
                .collect::<String>()
        };
        let initial = draw(&mut grid, &s, &input);
        assert!(
            initial.contains('保') && initial.contains('返'),
            "{initial}"
        );
        let mut read = String::new();
        for key in (0..16)
            .map(|_| Key::PageUp)
            .chain((0..16).map(|_| Key::PageDown))
        {
            grid.key(&mut s, &mut input, key).unwrap();
            read.push_str(&draw(&mut grid, &s, &input));
            assert_eq!(s.dialog().unwrap().index, 0);
        }
        assert!(
            read.contains("FIRST") && read.contains("LAST") && read.contains('写'),
            "{read}"
        );
        grid.key(&mut s, &mut input, Key::Escape).unwrap();
        assert!(s.dialog().is_none());
        assert_eq!(s.form().focus_id(), Some("open"));
        assert!(!s.notice().text.contains("成功"));
    }
}
