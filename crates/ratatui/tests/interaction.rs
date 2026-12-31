use cellweft_core::*;
use cellweft_ratatui::{Grid, Input, Key};
use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};
fn make(n: usize) -> Session {
    let mut fields = vec![
        Field::switch("wrap", "换行", true),
        Field::text("name", "名字", "读者", 20),
        Field::stepper("gap", "留白", 1, 0, 6, "em"),
        Field::choice("type", "字体", "song", [("song", "宋体"), ("hei", "黑体")]),
    ];
    fields.extend((0..n).map(|i| Field::switch(&format!("item{i}"), &format!("备选 {i}"), false)));
    Session::new("test", "测试", fields).unwrap()
}
fn paint(g: &mut Grid, s: &Session, i: &Input, w: u16, h: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    terminal.draw(|f| g.draw(f, s, i, 0)).unwrap();
    terminal.backend().buffer().clone()
}
fn find(b: &Buffer, token: &str) -> (u16, u16) {
    let n = b
        .content
        .iter()
        .position(|c| c.symbol() == token)
        .expect(token);
    (n as u16 % b.area.width, n as u16 / b.area.width)
}
#[test]
fn small_and_large_windows_and_overlays() {
    let mut s = make(8);
    let mut g = Grid::default();
    let mut i = Input::default();
    for w in [1, 23, 24, 40, 60, 80, 93, 120, 160] {
        for h in [1, 5, 6, 8, 9, 10, 12, 16, 20, 24, 40] {
            let b = paint(&mut g, &s, &i, w, h);
            if w >= 24 && h >= 6 {
                find(&b, "换");
            }
            for intent in [
                Intent::Help,
                Intent::Palette,
                Intent::Select { id: "type".into() },
            ] {
                i.issue(&mut s, intent).unwrap();
                paint(&mut g, &s, &i, w, h);
                i.key(&mut s, Key::Escape).unwrap();
            }
            s.send(Intent::on("wrap", Action::Focus)).unwrap();
        }
    }
}
#[test]
fn scroll_resize_and_modal_click_isolation() {
    let mut s = make(50);
    let mut g = Grid::default();
    let mut i = Input::default();
    s.send(Action::Previous).unwrap();
    let b = paint(&mut g, &s, &i, 40, 12);
    let old = g.generation();
    let (x, y) = find(&b, ">");
    g.click(old, x, y, &mut s, &mut i).unwrap();
    assert_eq!(s.form().values()["item49"], Value::Flag(true));
    assert_eq!(g.click(old, x, y, &mut s, &mut i), Err(Reject::Stale));
    paint(&mut g, &s, &i, 80, 24);
    assert_eq!(g.click(old, x, y, &mut s, &mut i), Err(Reject::Stale));
    s.send(Intent::Discard).unwrap();
    paint(&mut g, &s, &i, 80, 24);
    g.click(g.generation(), 3, 8, &mut s, &mut i).unwrap();
    assert_eq!(s.dialog().unwrap().kind, DialogKind::Discard);
    i.key(&mut s, Key::Escape).unwrap();
    assert_eq!(s.form().focus_id(), Some("item49"));
}
#[test]
fn keyboard_and_pointer_use_same_action() {
    let mut s = make(0);
    let mut g = Grid::default();
    let mut i = Input::default();
    let b = paint(&mut g, &s, &i, 80, 24);
    let (x, y) = find(&b, "+");
    g.click(g.generation(), x, y, &mut s, &mut i).unwrap();
    assert_eq!(s.form().values()["gap"], Value::Number(2));
    let mut k = make(0);
    for key in [Key::Down, Key::Tab, Key::Move(Motion::Right, false)] {
        i.key(&mut k, key).unwrap();
    }
    assert_eq!(s.document(), k.document());
    assert_eq!(s.form().focus_id(), k.form().focus_id());
}
#[test]
fn arrows_follow_the_painted_grid_but_tab_and_editing_keep_their_order() {
    use cellweft_core::layout::grid;
    for mut g in [Grid::default(), Grid::touch()] {
        let mut s = Session::page(
            "home",
            "首页",
            grid(
                2,
                20,
                [
                    Field::text("q", "书名", "海风", 20),
                    Field::button("find", "查找"),
                    Field::button("books", "书架"),
                    Field::button("more", "更多"),
                ],
            ),
        )
        .unwrap()
        .spatial_navigation();
        let mut input = Input::default();
        let right = Key::Move(Motion::Right, false);
        let left = Key::Move(Motion::Left, false);
        for (key, id) in [
            (right.clone(), "find"),
            (Key::Down, "more"),
            (left.clone(), "books"),
            (Key::BackTab, "find"),
            (Key::Tab, "books"),
            (Key::Up, "q"),
            (Key::Enter, "q"),
            (left.clone(), "q"),
            (Key::Char('上'), "q"),
        ] {
            paint(&mut g, &s, &input, 84, 24);
            g.key(&mut s, &mut input, key).unwrap();
            assert_eq!(s.form().focus_id(), Some(id));
        }
        assert_eq!(input.editing().unwrap().1.text(), "海上风");
        g.key(&mut s, &mut input, Key::Escape).unwrap();
        assert_eq!(s.form().values()["q"], Value::Text("海风".into()));
        paint(&mut g, &s, &input, 32, 12);
        g.key(&mut s, &mut input, right).unwrap();
        assert_eq!(s.form().focus_id(), Some("q"));
        g.key(&mut s, &mut input, Key::Down).unwrap();
        assert_eq!(s.form().focus_id(), Some("find"));
        assert!(!s.notice().error);
    }
}

#[test]
fn touch_bar_only_offers_horizontal_movement_in_a_row() {
    let mut s = Session::page(
        "home",
        "首页",
        layout::grid(
            2,
            28,
            [Field::button("a", "书架"), Field::button("b", "更多")],
        ),
    )
    .unwrap()
    .spatial_navigation();
    let mut g = Grid::touch();
    let mut input = Input::default();
    let wide = paint(&mut g, &s, &input, 84, 24);
    let (x, y) = find(&wide, "→");
    assert!(y >= 22);
    g.touch_start(x, y);
    g.touch_end(x, y, &mut s, &mut input).unwrap();
    assert_eq!(s.form().focus_id(), Some("b"));
    let narrow = paint(&mut g, &s, &input, 48, 24);
    assert!(
        !narrow
            .content
            .iter()
            .any(|cell| matches!(cell.symbol(), "←" | "→"))
    );
}

#[test]
fn editor_traps_shortcuts_and_palette_searches_cjk() {
    let mut s = make(0);
    let mut i = Input::default();
    for key in [
        Key::Char('/'),
        Key::Paste("名字".into()),
        Key::Enter,
        Key::Enter,
        Key::Ctrl('a'),
        Key::Paste("敏👨‍👨‍👦".into()),
        Key::Backspace,
        Key::Char('q'),
        Key::Char('/'),
        Key::Char(' '),
    ] {
        i.key(&mut s, key).unwrap();
    }
    assert_eq!(i.editing().unwrap().1.text(), "敏q/ ");
    assert!(s.dialog().is_none());
    i.key(&mut s, Key::Escape).unwrap();
    assert_eq!(s.form().values()["name"], Value::Text("读者".into()));
    for key in [
        Key::Enter,
        Key::Ctrl('a'),
        Key::Paste("细雨".into()),
        Key::Tab,
    ] {
        i.key(&mut s, key).unwrap();
    }
    assert_eq!(s.form().values()["name"], Value::Text("细雨".into()));
    assert_eq!(s.form().focus_id(), Some("gap"));
}

#[test]
fn touch_waits_for_release_and_swipes_do_not_change_values() {
    let mut s = make(10);
    let mut g = Grid::touch();
    let mut input = Input::default();
    let screen = paint(&mut g, &s, &input, 40, 12);
    let (x, y) = find(&screen, "切");
    let before = s.document();
    g.touch_start(x, y);
    assert_eq!(s.document(), before);
    g.touch_move(x, y - 3);
    g.touch_end(x, y - 3, &mut s, &mut input).unwrap();
    assert_eq!(s.form().focus_id(), Some("name"));
    assert_eq!(s.document(), before);
    g.key(&mut s, &mut input, Key::Up).unwrap();
    paint(&mut g, &s, &input, 40, 12);
    g.touch_start(x, y);
    // Sliding off and back is not a tap.
    g.touch_move(x + 6, y);
    g.touch_end(x, y, &mut s, &mut input).unwrap();
    assert_eq!(s.document(), before);
    g.touch_start(x, y);
    g.invalidate();
    paint(&mut g, &s, &input, 40, 12);
    g.touch_end(x, y, &mut s, &mut input).unwrap();
    assert_eq!(s.document(), before);
    g.touch_start(x, y);
    paint(&mut g, &s, &input, 40, 12);
    g.touch_end(x, y + 1, &mut s, &mut input).unwrap();
    assert_eq!(s.form().values()["wrap"], Value::Flag(false));
}

#[test]
fn panel_wraps_and_scrolls_without_moving_the_form() {
    let mut s = make(1).panel("当前预览", |v| {
        format!("　　\u{1b}开头{:?}\n{}结尾", v["name"], "家👩‍👩‍👧‍👦".repeat(80))
    });
    let mut g = Grid::touch();
    let mut i = Input::default();
    g.key(&mut s, &mut i, Key::Char('v')).unwrap();
    assert_eq!(s.dialog().unwrap().kind, DialogKind::Panel);
    assert!(!s.dialog().unwrap().body.contains('\x1b'));
    let b = paint(&mut g, &s, &i, 24, 6);
    find(&b, "开");
    g.key(&mut s, &mut i, Key::Move(Motion::End, false))
        .unwrap();
    let b = paint(&mut g, &s, &i, 24, 6);
    find(&b, "尾");
    g.key(&mut s, &mut i, Key::Escape).unwrap();
    assert_eq!(s.form().focus_id(), Some("wrap"));
    assert!(!s.dirty());
    for (width, height) in [(24, 6), (40, 12), (80, 24), (120, 40)] {
        paint(&mut g, &s, &i, width, height);
        g.key(&mut s, &mut i, Key::F1).unwrap();
        paint(&mut g, &s, &i, width, height);
        g.key(&mut s, &mut i, Key::Escape).unwrap();
    }
}

#[test]
fn stepper_draft_only_commits_valid_integers_and_can_cancel() {
    let mut s = Session::new(
        "number",
        "数值",
        vec![Field::stepper("x", "X", 100, -100, 100, "px")],
    )
    .unwrap();
    let mut input = Input::default();
    input.key(&mut s, Key::Enter).unwrap();
    assert_eq!(input.selection(), Some("100"));
    input.key(&mut s, Key::Paste("300".into())).unwrap();
    assert_eq!(input.key(&mut s, Key::Enter), Err(Reject::Limit));
    assert_eq!(input.editing().unwrap().1.text(), "300");
    assert!(!s.dirty());
    input.key(&mut s, Key::Escape).unwrap();
    input.key(&mut s, Key::Paste("xx".into())).unwrap();
    assert_eq!(input.key(&mut s, Key::Ctrl('s')), Err(Reject::Integer));
    input.key(&mut s, Key::Ctrl('a')).unwrap();
    input.key(&mut s, Key::Paste("-52".into())).unwrap();
    let Signal::Store(doc) = input.key(&mut s, Key::Ctrl('s')).unwrap() else {
        panic!()
    };
    assert_eq!(doc.fields["x"], Value::Number(-52));
    assert!(!input.in_text());
}

#[test]
fn composed_grid_reflows_keeps_selection_and_hit_targets() {
    use cellweft_core::layout::*;
    let mut s = Session::page(
        "flow",
        "布局",
        stack([
            columns([
                section("甲组", [Field::slider("size", "字号", 14, 10, 25, "px")]),
                section(
                    "乙组",
                    [Field::segmented(
                        "align",
                        "对齐",
                        "c",
                        [("l", "左"), ("c", "中"), ("r", "右")],
                    )],
                ),
            ]),
            section("丙组", [Field::text("name", "名称", "海边", 14)]),
        ]),
    )
    .unwrap();
    let mut g = Grid::default();
    let mut input = Input::default();
    let b = paint(&mut g, &s, &input, 80, 24);
    let left = find(&b, "甲");
    let right = find(&b, "乙");
    assert_eq!(left.1, right.1);
    assert!(left.0 + 34 < right.0);
    let (x, y) = find(&b, "右");
    g.click(g.generation(), x, y, &mut s, &mut input).unwrap();
    assert_eq!(s.document().fields["align"], Value::Text("r".into()));
    assert!(s.dialog().is_none());
    let small = paint(&mut g, &s, &input, 33, 14);
    assert!(find(&small, "乙").1 > find(&small, "甲").1);
    assert_eq!(s.form().focus_id(), Some("align"));
    let wide = paint(&mut g, &s, &input, 118, 24);
    let (x, y) = find(&wide, "◆");
    g.click(g.generation(), x + 2, y, &mut s, &mut input)
        .unwrap();
    assert!(matches!(s.document().fields["size"],Value::Number(n) if n>14));
    for w in [24, 25, 38, 54, 71, 80, 91, 110, 130] {
        for h in [6, 7, 10, 16, 25, 40] {
            for id in ["align", "name", "size"] {
                s.send(Intent::on(id, Action::Focus)).unwrap();
                let b = paint(&mut g, &s, &input, w, h);
                let (_, y) = find(&b, ">");
                assert!(y < h);
            }
        }
    }
}

#[test]
fn terminal_uses_both_axes_and_rightmost_pane_hit_map() {
    use cellweft_core::layout::*;
    let mut s = Session::page(
        "page",
        "测试",
        columns([
            section("甲", [Field::switch("a", "开关", true)]),
            section("乙", [Field::switch("b", "目录", false)]),
        ]),
    )
    .unwrap()
    .with_layout(workspace())
    .panel("样章", |_| "月落".into());
    let mut g = Grid::default();
    let mut input = Input::default();
    let b = paint(&mut g, &s, &input, 242, 62);
    let (x, y) = find(&b, "展");
    assert!(x > 220 && y < 12);
    assert!(find(&b, "就").1 > 55);
    g.click(g.generation(), x, y, &mut s, &mut input).unwrap();
    assert_eq!(s.dialog().unwrap().body, "月落");
    g.key(&mut s, &mut input, Key::Escape).unwrap();
    let b = paint(&mut g, &s, &input, 242, 62);
    // The same name is printed in the section heading one row above the
    // navigation list. Hit the name in the left rail, as a user would.
    let scene = grid::Scene::terminal(&s, grid::Metrics::pointer(242, 62), 0);
    let nav = scene.region("nav:b").unwrap().rect;
    let (x, y) = (nav.x + 6, nav.y as u16);
    assert_eq!(b[(x, y)].symbol(), "乙");
    g.click(g.generation(), x, y, &mut s, &mut input).unwrap();
    assert_eq!(s.form().focus_id(), Some("b"));
    let plain = cellweft_ratatui::preview(&s, 242, 62, false).unwrap();
    assert_eq!(plain.lines().count(), 62);
    assert!(plain.contains("样章") && !plain.contains('\x1b'));
}

#[test]
fn reading_and_mixed_pages_can_scroll_past_the_last_field() {
    use cellweft_core::layout::*;
    for mixed in [true, false] {
        let text = paragraph(format!("起点\n{}终点", "测试行\n".repeat(38)));
        let body = if mixed {
            stack([Block::from(Field::button("b", "按键")), text.into()])
        } else {
            text.into()
        };
        let mut s = Session::page("page", "阅读", body)
            .unwrap()
            .with_layout(fullscreen());
        let mut g = Grid::default();
        let mut input = Input::default();
        let b = paint(&mut g, &s, &input, 80, 15);
        find(&b, "起");
        for _ in 0..8 {
            g.key(&mut s, &mut input, Key::PageDown).unwrap();
            paint(&mut g, &s, &input, 80, 15);
        }
        let b = paint(&mut g, &s, &input, 80, 15);
        find(&b, "终");
        for _ in 0..8 {
            g.key(&mut s, &mut input, Key::PageUp).unwrap();
        }
        let b = paint(&mut g, &s, &input, 80, 15);
        find(&b, "起");
    }
}

#[test]
fn animation_follows_the_scene_instead_of_a_terminal_size_threshold() {
    let s = make(0).artwork(Art {
        frames: &["a", "b"],
    });
    let mut g = Grid::default();
    let i = Input::default();
    paint(&mut g, &s, &i, 94, 22);
    assert!(g.animated());
    g.invalidate();
    assert!(!g.animated());
    let s = s.with_layout(layout::fluid());
    paint(&mut g, &s, &i, 200, 56);
    assert!(!g.animated());
}

#[test]
fn narrow_pages_leave_room_for_whole_soft_key_labels() {
    let mut s = make(0).with_layout(layout::centered(12));
    s.send(Intent::on("gap", Action::Focus)).unwrap();
    for width in [24, 25, 26, 27, 28, 30, 34, 40, 80, 180] {
        let touch = cellweft_ratatui::preview(&s, width, 12, true).unwrap();
        let bar = touch.lines().nth(10).unwrap();
        assert!(bar.contains("编辑") && bar.contains("查找"), "{bar}");
        let plain = cellweft_ratatui::preview(&s, width, 12, false).unwrap();
        assert!(plain.lines().last().unwrap().contains("q 退出"));
    }
}

#[test]
fn six_row_touch_keys_accept_the_second_row_without_triggering_neighbors() {
    let mut app = Session::new(
        "tiny",
        "测试",
        vec![
            Field::stepper("size", "字号", 18, 12, 24, "px"),
            Field::button("job", "检测"),
        ],
    )
    .unwrap()
    .on_button(|_, _| Response::task("检测", || Update::Progress(20)))
    .panel("样张", |_| "上\n中\n下\n尾\n终".to_owned());
    let mut grid = Grid::touch();
    let mut input = Input::default();
    let tap = |g: &mut Grid, s: &mut Session, i: &mut Input, label: &str| {
        let b = paint(g, s, i, 24, 6);
        let (x, y) = find(&b, label);
        g.touch_start(x, y + 1);
        g.touch_end(x, y + 1, s, i).unwrap()
    };
    tap(&mut grid, &mut app, &mut input, "编");
    assert!(input.editing().is_some());
    tap(&mut grid, &mut app, &mut input, "取");
    assert!(input.editing().is_none());
    tap(&mut grid, &mut app, &mut input, "查");
    assert_eq!(app.dialog().unwrap().kind, DialogKind::Palette);
    tap(&mut grid, &mut app, &mut input, "返");
    assert!(app.dialog().is_none());
    app.send(Intent::Panel).unwrap();
    tap(&mut grid, &mut app, &mut input, "↓");
    assert!(app.dialog().is_some());
    tap(&mut grid, &mut app, &mut input, "返");
    assert!(app.dialog().is_none());
    app.send(Intent::on("job", Action::Activate)).unwrap();
    tap(&mut grid, &mut app, &mut input, "取");
    assert!(app.progress().is_none());
    assert_eq!(tap(&mut grid, &mut app, &mut input, "退"), Signal::Exit);
}

#[test]
fn multiline_has_real_breaks_vertical_navigation_and_a_touch_confirm() {
    let mut app = Session::new(
        "note",
        "笔记",
        vec![Field::multiline("memo", "便笺", "开头", 100)],
    )
    .unwrap();
    let mut grid = Grid::touch();
    let mut input = Input::default();
    input.key(&mut app, Key::Enter).unwrap();
    input.key(&mut app, Key::Enter).unwrap();
    input
        .key(&mut app, Key::Paste("中👩‍👦e\u{301}\r\n终".into()))
        .unwrap();
    paint(&mut grid, &app, &input, 24, 6);
    grid.key(&mut app, &mut input, Key::Up).unwrap();
    assert_eq!(input.editing().unwrap().1.cursor(), "开头\n中".len());
    input.key(&mut app, Key::Char('A')).unwrap();
    let b = paint(&mut grid, &app, &input, 42, 9);
    let (x, y) = find(&b, "确");
    grid.touch_start(x, y + 1);
    grid.touch_end(x, y + 1, &mut app, &mut input).unwrap();
    assert_eq!(
        app.document().fields["memo"],
        Value::Text("开头\n中A👩‍👦e\u{301}\n终".into())
    );
    input.key(&mut app, Key::Enter).unwrap();
    input.key(&mut app, Key::Ctrl('a')).unwrap();
    input.key(&mut app, Key::Paste("x\ny".into())).unwrap();
    input.key(&mut app, Key::Ctrl('d')).unwrap();
    assert_eq!(app.document().fields["memo"], Value::Text("x\ny".into()));
    input.key(&mut app, Key::Ctrl('z')).unwrap();
    assert!(
        app.form()
            .current()
            .unwrap()
            .control
            .display()
            .contains("中A")
    );
}

#[test]
fn hover_press_cancel_and_slider_release_do_not_mutate_during_preview() {
    use ratatui::style::Modifier;
    let mut s = Session::new(
        "m9",
        "交互",
        vec![
            Field::slider("value", "比率", 10, 0, 100, "%"),
            Field::text("id", "只读编号", "07", 8).read_only(),
        ],
    )
    .unwrap();
    let mut g = Grid::default();
    let mut i = Input::default();
    let before = s.document();
    let b = paint(&mut g, &s, &i, 98, 24);
    let (x, y) = find(&b, "+");
    assert!(g.hover(x, y));
    assert!(!g.hover(x, y));
    let b = paint(&mut g, &s, &i, 98, 24);
    assert!(b[(x, y)].modifier.contains(Modifier::UNDERLINED));
    g.touch_start(x, y);
    let b = paint(&mut g, &s, &i, 98, 24);
    assert!(b[(x, y)].modifier.contains(Modifier::REVERSED));
    g.touch_move(x - 9, y);
    g.touch_end(x, y, &mut s, &mut i).unwrap();
    assert_eq!(s.document(), before);
    let b = paint(&mut g, &s, &i, 98, 24);
    assert!(
        !b[(x, y)]
            .modifier
            .intersects(Modifier::UNDERLINED | Modifier::REVERSED)
    );
    let (col, line) = find(&b, "只");
    assert!(!g.hover(col, line));
    let (a, b) = find(&b, "◆");
    g.touch_start(a, b);
    g.touch_move(a + 5, b);
    let frame = paint(&mut g, &s, &i, 98, 24);
    assert!(frame[(a + 5, b)].modifier.contains(Modifier::REVERSED));
    assert_eq!(s.document(), before);
    g.touch_end(a + 5, b, &mut s, &mut i).unwrap();
    assert!(matches!(s.form().values()["value"], Value::Number(n) if n > 10));
    s.send(Intent::Undo).unwrap();
    assert_eq!(s.document(), before);
    assert!(!s.can_undo());
}

#[test]
fn swapping_sessions_expires_clicks_and_held_touches() {
    let a = make(0);
    let mut b = make(0);
    let mut input = Input::default();
    let mut g = Grid::touch();
    let (x, y) = find(&paint(&mut g, &a, &input, 80, 24), "换");
    assert_eq!(
        g.click(g.generation(), x, y, &mut b, &mut input),
        Err(Reject::Stale)
    );
    assert!(!b.dirty());
    g.touch_start(x, y);
    paint(&mut g, &b, &input, 80, 24);
    let _ = g.touch_end(x, y, &mut b, &mut input);
    assert!(!b.dirty());
    g.click(g.generation(), x, y, &mut b, &mut input).unwrap();
    assert!(b.dirty());
}

#[test]
fn swapped_session_cannot_receive_the_previous_typing_buffer() {
    let mut a = make(0);
    let mut b = make(0);
    let mut input = Input::default();
    input
        .issue(&mut a, Intent::on("name", Action::Activate))
        .unwrap();
    input.key(&mut a, Key::Char('森')).unwrap();
    b.send(Intent::on("name", Action::Focus)).unwrap();
    let mut g = Grid::default();
    assert!(
        !paint(&mut g, &b, &input, 80, 24)
            .content
            .iter()
            .any(|c| c.symbol() == "森")
    );
    assert_eq!(input.commit(&mut b), Err(Reject::Stale));
    assert!(!b.dirty());
    assert!(!input.in_text());
    input.key(&mut b, Key::Enter).unwrap();
    input.key(&mut b, Key::Char('新')).unwrap();
    b.load(b.document()).unwrap();
    assert_eq!(input.commit(&mut b), Err(Reject::Stale));
    assert!(!b.dirty());
}

#[test]
fn a_held_cancel_survives_announced_progress() {
    let mut s = Session::new("probe", "任务", vec![Field::button("go", "开始")])
        .unwrap()
        .on_button(|_, _| Response::task("处理中", || Update::Progress(25)));
    s.send(Action::Activate).unwrap();
    let ticket = s.progress().unwrap().ticket;
    let mut g = Grid::touch();
    let mut input = Input::default();
    let (x, y) = find(&paint(&mut g, &s, &input, 60, 24), "取");
    g.touch_start(x, y);
    s.advance(ticket).unwrap();
    paint(&mut g, &s, &input, 60, 24);
    g.touch_end(x, y, &mut s, &mut input).unwrap();
    assert!(s.progress().is_none());
}

#[test]
fn tall_controls_keep_their_ink_cursor_and_clicks_on_the_same_field() {
    use cellweft_core::grid::{Metrics, Scene};

    let mut s = make(0).style(Style::default().density(Density::Comfortable));
    s.send(Intent::on("name", Action::Focus)).unwrap();
    let mut grid = Grid::default();
    let mut input = Input::default();
    let scene = Scene::terminal(&s, Metrics::pointer(82, 32), 0);
    let rect = scene.region("field:name").unwrap().rect;
    assert_eq!(rect.h, 3);
    let (first, middle, last) = (rect.y as u16, rect.y as u16 + 1, rect.y as u16 + 2);
    let idle = paint(&mut grid, &s, &input, 82, 32);
    assert_eq!(find(&idle, "名").1, middle);
    let (x, y) = find(&idle, "读");
    assert_eq!(y, middle);
    assert_eq!(idle[(x, first)].bg, idle[(x, middle)].bg);
    assert_eq!(idle[(x, last)].bg, idle[(x, middle)].bg);
    assert_eq!(idle[(x, first)].symbol(), " ");
    assert_eq!(idle[(x, last)].symbol(), " ");

    use ratatui::style::Modifier;
    assert!(grid.hover(x, first));
    let hover = paint(&mut grid, &s, &input, 82, 32);
    assert!(hover[(x, middle)].modifier.contains(Modifier::UNDERLINED));
    assert!(!hover[(x, first)].modifier.contains(Modifier::UNDERLINED));
    assert!(!hover[(x, last)].modifier.contains(Modifier::UNDERLINED));

    for row in [first, middle, last] {
        grid.click(grid.generation(), x, row, &mut s, &mut input)
            .unwrap();
        input.key(&mut s, Key::Ctrl('a')).unwrap();
        input.key(&mut s, Key::Paste("雨7".into())).unwrap();
        let mut term = Terminal::new(TestBackend::new(82, 32)).unwrap();
        term.draw(|f| grid.draw(f, &s, &input, 0)).unwrap();
        let caret = term.get_cursor_position().unwrap();
        let buffer = term.backend().buffer();
        assert_eq!((caret.x, caret.y), (x + 3, middle));
        assert_eq!(find(buffer, "雨"), (x, middle));
        for token in [">", "名", "│"] {
            let pos = find(&idle, token);
            assert_eq!(idle[pos], buffer[pos]);
        }
        assert_eq!(buffer[(x, first)].bg, idle[(x, first)].bg);
        assert_eq!(buffer[(x, last)].bg, idle[(x, last)].bg);
        assert!(!buffer.content.iter().any(|cell| cell.symbol() == "读"));
        input.key(&mut s, Key::Escape).unwrap();
        assert_eq!(
            find(&paint(&mut grid, &s, &input, 82, 32), "读"),
            (x, middle)
        );
    }
}

#[test]
fn paging_past_the_top_padding_does_not_disable_a_visible_label() {
    let names = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛"];
    let mut s = Session::new(
        "clip",
        "列表",
        names
            .iter()
            .enumerate()
            .map(|(i, label)| Field::switch(&format!("opt{i}"), label, false))
            .collect(),
    )
    .unwrap()
    .chrome(Chrome {
        header: false,
        ..Chrome::minimal()
    })
    .with_layout(layout::fullscreen())
    .style(Style::default().density(Density::Comfortable).gap(2, 1));
    let mut grid = Grid::default();
    let mut input = Input::default();
    let before = paint(&mut grid, &s, &input, 56, 10);
    assert_eq!(find(&before, "丙").1, 9);
    grid.key(&mut s, &mut input, Key::PageDown).unwrap();
    let visible = paint(&mut grid, &s, &input, 56, 10);
    let (x, y) = find(&visible, "丙");
    assert_eq!(y, 0);
    grid.click(grid.generation(), x, y, &mut s, &mut input)
        .unwrap();
    assert_eq!(s.form().values()["opt2"], Value::Flag(true));
}
