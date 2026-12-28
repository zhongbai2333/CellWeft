use super::{Artwork, Brush, Canvas, artwork};
use crate::{Tone, layout::Block};
use unicode_width::UnicodeWidthChar;

/// A compact 5 × 5 uppercase display alphabet designed on the character grid.
/// Unsupported strings (including CJK) stay intact as normal, readable text.
pub struct Banner {
    title: String,
    fill: char,
    brush: Brush,
    tracking: u16,
}
pub fn banner(label: &str) -> Banner {
    Banner {
        title: label.to_owned(),
        fill: '█',
        brush: Tone::Accent.into(),
        tracking: 1,
    }
}
impl Banner {
    pub fn glyph(mut self, ch: char) -> Self {
        if ch.width() == Some(1) && !ch.is_control() {
            self.fill = ch;
        }
        self
    }
    pub fn brush(mut self, brush: impl Into<Brush>) -> Self {
        self.brush = brush.into();
        self
    }
    pub fn tracking(mut self, cells: u16) -> Self {
        self.tracking = cells.min(16);
        self
    }
    pub fn canvas(&self) -> Canvas {
        let label = self.title.to_ascii_uppercase();
        let step = 5 + usize::from(self.tracking);
        let width = label
            .len()
            .saturating_mul(step)
            .saturating_sub(self.tracking.into());
        if width > usize::from(u16::MAX) || label.bytes().any(|c| font(c).is_none()) {
            return Canvas::parse(&self.title, self.brush);
        }
        let mut c = Canvas::new(width as u16, 5);
        let symbol = self.fill.to_string();
        for (i, ch) in label.bytes().enumerate() {
            for (y, mask) in font(ch).unwrap().iter().enumerate() {
                for x in 0..5 {
                    if mask & (16 >> x) != 0 {
                        c.text((i * step + x) as i32, y as i32, &symbol, self.brush);
                    }
                }
            }
        }
        c
    }
    pub fn responsive(self) -> Artwork {
        artwork()
            .wide(self.canvas())
            .compact(Canvas::parse(&self.title, self.brush))
            .alt(self.title)
    }
}
impl From<Banner> for Block {
    fn from(b: Banner) -> Self {
        b.responsive().into()
    }
}
pub(super) fn font(ch: u8) -> Option<[u8; 5]> {
    let rows = match ch {
        b'A' => [14, 17, 31, 17, 17],
        b'B' => [30, 17, 30, 17, 30],
        b'C' => [15, 16, 16, 16, 15],
        b'D' => [30, 17, 17, 17, 30],
        b'E' => [31, 16, 30, 16, 31],
        b'F' => [31, 16, 30, 16, 16],
        b'G' => [15, 16, 23, 17, 15],
        b'H' => [17, 17, 31, 17, 17],
        b'I' => [31, 4, 4, 4, 31],
        b'J' => [7, 2, 2, 18, 12],
        b'K' => [17, 18, 28, 18, 17],
        b'L' => [16, 16, 16, 16, 31],
        b'M' => [17, 27, 21, 17, 17],
        b'N' => [17, 25, 21, 19, 17],
        b'O' => [14, 17, 17, 17, 14],
        b'P' => [30, 17, 30, 16, 16],
        b'Q' => [14, 17, 17, 21, 15],
        b'R' => [30, 17, 30, 18, 17],
        b'S' => [15, 16, 14, 1, 30],
        b'T' => [31, 4, 4, 4, 4],
        b'U' => [17, 17, 17, 17, 14],
        b'V' => [17, 17, 17, 10, 4],
        b'W' => [17, 17, 21, 27, 17],
        b'X' => [17, 10, 4, 10, 17],
        b'Y' => [17, 10, 4, 4, 4],
        b'Z' => [31, 2, 4, 8, 31],
        b'0' => [14, 19, 21, 25, 14],
        b'1' => [4, 12, 4, 4, 14],
        b'2' => [30, 1, 14, 16, 31],
        b'3' => [30, 1, 14, 1, 30],
        b'4' => [18, 18, 31, 2, 2],
        b'5' => [31, 16, 30, 1, 30],
        b'6' => [14, 16, 30, 17, 14],
        b'7' => [31, 1, 2, 4, 8],
        b'8' => [14, 17, 14, 17, 14],
        b'9' => [14, 17, 15, 1, 14],
        b' ' => [0; 5],
        b'-' => [0, 0, 31, 0, 0],
        b'_' => [0, 0, 0, 0, 31],
        b'.' => [0, 0, 0, 0, 4],
        b'+' => [0, 4, 31, 4, 0],
        b'/' => [1, 2, 4, 8, 16],
        _ => return None,
    };
    Some(rows)
}
