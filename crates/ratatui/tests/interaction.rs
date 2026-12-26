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
    let (x, y) = find(&wide, "●");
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
