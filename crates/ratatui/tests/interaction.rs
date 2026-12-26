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
