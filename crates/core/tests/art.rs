#![cfg(feature = "art")]
use cellweft_core::{
    Intent,
    grid::{Metrics, Surface},
    prelude::*,
};

#[test]
fn wide_glyphs_are_never_split_and_transparent_cells_do_not_erase() {
    let mut base = Canvas::new(10, 3);
    base.text(0, 0, "甲乙👩‍👩‍👧‍👧e\u{301}a", Tone::Positive);
    let tile = Canvas::parse(" *  星", Brush::new(0xff7766).bold());
    base.overlay(0, 0, &tile);
    assert!(base.glyph_at(0, 0).is_none());
    assert_eq!(base.glyph_at(1, 0).unwrap().0, "*");
    assert_eq!(base.glyph_at(2, 0).unwrap().0, "乙");
    assert_eq!(base.glyph_at(4, 0).unwrap().0, "星");
    assert_eq!(base.glyph_at(6, 0).unwrap().0, "e\u{301}");
    base.text(9, 0, "汉", Tone::Foreground)
        .text(-1, 1, "汉Z", Tone::Foreground);
    assert!(base.glyph_at(9, 0).is_none());
    assert!(base.glyph_at(0, 1).is_none());
    assert_eq!(base.glyph_at(1, 1).unwrap().0, "Z");
    base.line((i32::MIN, 2), (i32::MAX, 2), '#', Tone::Muted);
    for x in 0..10 {
        assert_eq!(base.glyph_at(x, 2).unwrap().0, "#");
    }
    base.overlay(i32::MAX, i32::MAX, &tile);
    base.erase(5, 0);
    assert!(base.glyph_at(4, 0).is_none());
}
#[test]
fn braille_has_eight_addressable_pixels_and_clipped_paths() {
    let mut b = BrailleCanvas::new(4, 4);
    assert_eq!((b.pixel_width(), b.pixel_height()), (8, 16));
    b.line((0, -100), (0, 4)).line((1, 3), (1, 0));
    assert_eq!(b.canvas(Tone::Positive).glyph_at(0, 0).unwrap().0, "⣿");
    b.pixel(1, 3, false);
    assert_eq!(b.canvas(Tone::Error).glyph_at(0, 0).unwrap().0, "⡿");
    b.circle((4, 8), 2);
    assert!(b.canvas(Tone::Accent).glyph_at(3, 2).is_some());
}
#[test]
fn art_selects_one_complete_variant_and_can_fall_back_to_text() {
    let wide = Canvas::parse("   X\n   Y..............!\n   Z", Tone::Accent);
    let mut s = Session::page(
        "art",
        "图画",
        artwork()
            .wide(wide)
            .compact("Tiny")
            .alt("山海")
            .tint("X", 0x00abcd),
    )
    .unwrap()
    .with_layout(fullscreen());
    let mut ui = Surface::default();
    let a = ui.render(&s, Metrics::pointer(120, 35), 0);
    let ink = |letter: &str| a.ink.iter().find(|i| i.text.starts_with(letter)).unwrap();
    assert_eq!(ink("X").rect.x, ink("Y.").rect.x);
    assert_eq!(ink("X").rect.x, ink("Z").rect.x);
    assert_eq!(ink("X").color, 0x00abcd);
    assert_eq!(a.region("component:0").unwrap().label, "山海");
    let b = ui.render(&s, Metrics::touch(16, 24), 0);
    assert!(b.ink.iter().any(|i| i.text == "Tiny"));
    s.send(Intent::Art).unwrap();
    let c = ui.render(&s, Metrics::pointer(120, 35), 0);
    assert!(c.ink.iter().any(|i| i.text == "山"));
    assert!(!c.ink.iter().any(|i| i.text == "Tiny"));
    assert_eq!(c.region("component:0").unwrap().label, "山海");
}
#[test]
fn legacy_picture_anchors_the_whole_envelope_instead_of_each_line() {
    let s = Session::new("align", "字标", vec![Field::switch("test", "测试", true)])
        .unwrap()
        .artwork(Art {
            frames: &["  X\n  Y---", "  Z-------"],
        });
    let mut ui = Surface::default();
    let mut columns = Vec::new();
    for (phase, glyph) in ["  X", "  Y", "  Z"].iter().enumerate() {
        let a = ui.render(&s, Metrics::pointer(180, 45), usize::from(phase == 2));
        columns.push(
            a.ink
                .iter()
                .find(|i| i.text.starts_with(glyph))
                .unwrap()
                .rect
                .x,
        );
    }
    assert!(columns.iter().all(|x| *x == columns[0]));
}
#[test]
fn display_type_and_sprite_indexing_are_deterministic() {
    let c = banner("CellWeft").glyph('#').canvas();
    assert_eq!((c.width(), c.height()), (47, 5));
    let chinese = banner("中文").canvas();
    assert_eq!((chinese.width(), chinese.height()), (4, 1));
    let clip = sprite(["A", "BB", "C\nD"])
        .interval(80)
        .playback(Playback::PingPong);
    assert_eq!(clip.size(), (2, 2));
    for (ms, text) in [
        (0, "A"),
        (79, "A"),
        (80, "B"),
        (160, "C"),
        (240, "B"),
        (320, "A"),
    ] {
        assert_eq!(clip.frame_at(ms).unwrap().glyph_at(0, 0).unwrap().0, text);
    }
    assert!(sprite(Vec::<Canvas>::new()).frame_at(u64::MAX).is_none());
}

#[test]
fn styled_assets_keep_colors_across_lines_without_splitting_graphemes() {
    let base = Brush::new(Tone::Accent);
    let c = Canvas::from_ansi(
        " \x1b[1;38;5;196;48;2;17;34;51m海 \r\ne\x1b[92;22;49m\u{301}A \x1b[m*",
        base,
    )
    .unwrap();
    let red = Brush::new(0xff0000u32).on(0x112233u32).bold();
    assert_eq!((c.width(), c.height()), (4, 2));
    assert_eq!(c.glyph_at(0, 0), None);
    assert_eq!(c.glyph_at(1, 0), Some(("海", red)));
    assert_eq!(c.glyph_at(3, 0), Some((" ", red)));
    assert_eq!(c.glyph_at(0, 1), Some(("e\u{301}", red)));
    assert_eq!(c.glyph_at(1, 1), Some(("A", Brush::new(0x00ff00u32))));
    assert_eq!(c.glyph_at(2, 1), None);
    assert_eq!(c.glyph_at(3, 1), Some(("*", base)));
    let more = Canvas::from_ansi("\x1b[38;5;255;44m!\x1b[39;107m.", base).unwrap();
    assert_eq!(
        more.glyph_at(0, 0).unwrap().1,
        Brush::new(0xeeeeeeu32).on(0x000080u32)
    );
    assert_eq!(more.glyph_at(1, 0).unwrap().1, base.on(0xffffffu32));
    let mut s = Session::page(
        "sgr",
        "插画",
        stack(blocks![
            ascii_art(c).alt("海"),
            Field::switch("star", "收藏", false)
        ]),
    )
    .unwrap();
    let mut surface = Surface::default();
    let view = surface.render(&s, Metrics::pointer(80, 24), 0);
    assert!(view.ink.iter().any(|i| i.text == "海" && i.bold));
    assert!(!view.ink.iter().any(|i| i.text.contains('\x1b')));
    s.send(Intent::Art).unwrap();
    assert!(
        surface
            .render(&s, Metrics::pointer(80, 24), 0)
            .ink
            .iter()
            .any(|i| i.text == "海" && !i.bold)
    );
}

#[test]
fn styled_assets_reject_truncated_color_cursor_control_and_oversized_input() {
    let prefix = "港\r\nA";
    for bad in [
        "\x1b[38;5;256m",
        "\x1b[38;2;255m",
        "\x1b[",
        "\x1b[2J",
        "\x1b]0;title\x07",
        "\x1b[?25h",
        "\x1b[31m\x1b[2K",
        "\x07",
        "\u{9b}",
    ] {
        let control = if bad.starts_with("\x1b[31m") { 5 } else { 0 };
        assert_eq!(
            Canvas::from_ansi(&format!("{prefix}{bad}"), Tone::Accent).unwrap_err(),
            AnsiError::Unsupported {
                offset: prefix.len() + control
            }
        );
    }
    assert_eq!(
        Canvas::from_ansi(&" ".repeat(65536), Tone::Muted).unwrap_err(),
        AnsiError::TooLarge
    );
    assert_eq!(
        Canvas::from_ansi(&"\n".repeat(65536), Tone::Muted).unwrap_err(),
        AnsiError::TooLarge
    );
}
