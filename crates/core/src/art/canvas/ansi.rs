//! Read styled text, never execute a terminal stream.
use super::{Brush, Canvas, Tint};
use std::fmt;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnsiError {
    /// Zero-based byte position of the offending control or escape.
    Unsupported {
        offset: usize,
    },
    TooLarge,
}
impl fmt::Display for AnsiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported { offset } => {
                write!(f, "字符画在字节 {offset} 处包含无效或不支持的控制指令")
            }
            Self::TooLarge => f.write_str("字符画超出 65535 × 65535 格"),
        }
    }
}
impl std::error::Error for AnsiError {}

fn indexed(n: u8) -> Tint {
    const BASE: [u32; 16] = [
        0x000000, 0x800000, 0x008000, 0x808000, 0x000080, 0x800080, 0x008080, 0xc0c0c0, 0x808080,
        0xff0000, 0x00ff00, 0xffff00, 0x0000ff, 0xff00ff, 0x00ffff, 0xffffff,
    ];
    Tint::Rgb(match n {
        0..=15 => BASE[usize::from(n)],
        16..=231 => {
            let v = n - 16;
            let step = |i| if i == 0 { 0 } else { 55 + u32::from(i) * 40 };
            (step(v / 36) << 16) | (step(v / 6 % 6) << 8) | step(v % 6)
        }
        _ => (8 + u32::from(n - 232) * 10) * 0x010101,
    })
}

fn apply(brush: &mut Brush, default: Brush, codes: &str) -> Option<()> {
    let mut parts = codes.split(';');
    while let Some(code) = parts.next() {
        let n = if code.is_empty() {
            0
        } else {
            code.parse::<u8>().ok()?
        };
        match n {
            0 => *brush = default,
            1 => brush.bold = true,
            22 => brush.bold = false,
            30..=37 => brush.foreground = indexed(n - 30),
            40..=47 => brush.background = Some(indexed(n - 40)),
            90..=97 => brush.foreground = indexed(n - 90 + 8),
            100..=107 => brush.background = Some(indexed(n - 100 + 8)),
            39 => brush.foreground = default.foreground,
            49 => brush.background = default.background,
            38 | 48 => {
                let mut next = || parts.next()?.parse::<u8>().ok();
                let tint = match next()? {
                    5 => indexed(next()?),
                    2 => Tint::Rgb(u32::from_be_bytes([0, next()?, next()?, next()?])),
                    _ => return None,
                };
                if n == 38 {
                    brush.foreground = tint;
                } else {
                    brush.background = Some(tint);
                }
            }
            _ => return None,
        }
    }
    Some(())
}

impl Canvas {
    /// Import UTF-8 art containing ANSI SGR bold and foreground/background
    /// colors (16, 256 and 24-bit). A reset restores the caller's base brush.
    /// LF and CRLF start a new line. Unpainted spaces are transparent.
    /// Other controls, cursor motion and malformed sequences are errors.
    ///
    ///     use cellweft_core::prelude::*;
    ///     let art = Canvas::from_ansi("\x1b[1;33m★\x1b[0m  海", Tone::Foreground)?;
    ///     assert!(art.glyph_at(0, 0).unwrap().1.bold);
    ///     # Ok::<_, AnsiError>(())
    pub fn from_ansi(source: &str, default: impl Into<Brush>) -> Result<Self, AnsiError> {
        let default = default.into();
        let mut brush = default;
        let mut canvas = Self::new(0, 0);
        let mut offset = 0;
        let mut text = String::new();
        let mut spans = Vec::new();
        for line in source.split_inclusive('\n') {
            let y = canvas.height;
            canvas.height = y.checked_add(1).ok_or(AnsiError::TooLarge)?;
            let mut rest = line
                .strip_suffix("\r\n")
                .or_else(|| line.strip_suffix('\n'))
                .unwrap_or(line);
            let end = offset + rest.len();
            text.clear();
            spans.clear();
            while !rest.is_empty() {
                let cut = rest.find(char::is_control).unwrap_or(rest.len());
                if cut > 0 {
                    spans.push((text.len(), brush));
                    text.push_str(&rest[..cut]);
                    rest = &rest[cut..];
                }
                if rest.is_empty() {
                    break;
                }
                let error = AnsiError::Unsupported {
                    offset: end - rest.len(),
                };
                let (codes, tail) = rest
                    .strip_prefix("\x1b[")
                    .and_then(|s| s.split_once('m'))
                    .ok_or(error)?;
                if !codes.bytes().all(|b| b.is_ascii_digit() || b == b';') {
                    return Err(error);
                }
                apply(&mut brush, default, codes).ok_or(error)?;
                rest = tail;
            }
            // Segment the visible text once, so a color change between a base
            // character and a combining mark cannot split the glyph.
            let mut x = 0u16;
            let mut style = default;
            let mut changes = spans.iter().copied().peekable();
            for (pos, glyph) in text.grapheme_indices(true) {
                while let Some((_, next)) = changes.next_if(|(at, _)| *at <= pos) {
                    style = next;
                }
                let w = u16::try_from(glyph.width()).map_err(|_| AnsiError::TooLarge)?;
                let right = x.checked_add(w).ok_or(AnsiError::TooLarge)?;
                canvas.width = canvas.width.max(right);
                if glyph != " " || style.background.is_some() {
                    canvas.insert(i32::from(x), i32::from(y), glyph, w.into(), style);
                }
                x = right;
            }
            offset += line.len();
        }
        Ok(canvas)
    }
}
