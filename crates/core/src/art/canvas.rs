//! Sparse compositing in character cells. Coordinates are signed so the same
//! clipped primitives can move through a viewport without integer wraparound.
mod ansi;
pub use ansi::AnsiError;

use crate::{Align, Theme, Tone, component::Painter, grid::Cells};
use std::collections::BTreeMap;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// Color roles follow the user's active theme. Literal RGB is useful for
/// decorations; high contrast always restores a readable semantic color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Role(Tone),
    Rgb(u32),
}
impl From<Tone> for Tint {
    fn from(t: Tone) -> Self {
        Self::Role(t)
    }
}
impl From<u32> for Tint {
    fn from(color: u32) -> Self {
        Self::Rgb(color & 0xffffff)
    }
}
impl Tint {
    pub fn resolve(self, t: Theme) -> u32 {
        match self {
            Self::Role(r) => r.color(t),
            Self::Rgb(_) if t.background == 0 && t.foreground == 0xffffff => t.foreground,
            Self::Rgb(rgb) => rgb & 0xffffff,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Brush {
    pub foreground: Tint,
    pub background: Option<Tint>,
    pub bold: bool,
}
impl Brush {
    pub fn new(color: impl Into<Tint>) -> Self {
        Self {
            foreground: color.into(),
            background: None,
            bold: false,
        }
    }
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    pub fn on(mut self, background: impl Into<Tint>) -> Self {
        self.background = Some(background.into());
        self
    }
}
impl<T: Into<Tint>> From<T> for Brush {
    fn from(color: T) -> Self {
        Self::new(color)
    }
}
#[derive(Debug, Clone)]
struct Glyph {
    text: String,
    width: u16,
    brush: Brush,
}

/// Only occupied cells allocate. A double-width grapheme has one entry,
/// anchored at its leading cell, including after overlays and clipping.
#[derive(Debug, Clone)]
pub struct Canvas {
    width: u16,
    height: u16,
    glyphs: BTreeMap<(u16, u16), Glyph>,
}
pub type ArtLayer = Canvas;
impl Canvas {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            glyphs: BTreeMap::new(),
        }
    }
    pub fn width(&self) -> u16 {
        self.width
    }
    pub fn height(&self) -> u16 {
        self.height
    }
    pub fn clear(&mut self) {
        self.glyphs.clear()
    }
    pub fn glyph_at(&self, x: u16, y: u16) -> Option<(&str, Brush)> {
        self.glyphs.get(&(y, x)).map(|g| (g.text.as_str(), g.brush))
    }
    /// Spaces in imported art are transparent. Leading and trailing cells
    /// still contribute to the envelope. CRLF and LF are equivalent.
    pub fn parse(source: &str, brush: impl Into<Brush>) -> Self {
        let width = source
            .lines()
            .map(|s| {
                s.graphemes(true)
                    .filter(|g| !g.contains(char::is_control))
                    .map(|g| g.width())
                    .sum::<usize>()
            })
            .max()
            .unwrap_or(0);
        let mut canvas = Self::new(
            width.min(u16::MAX.into()) as u16,
            source.lines().count().min(u16::MAX.into()) as u16,
        );
        let brush = brush.into();
        for (y, line) in source.lines().take(canvas.height.into()).enumerate() {
            canvas.line_text(0, y as i32, line, brush, true);
        }
        canvas
    }
    /// Replace the complete grapheme touching this cell, including continuations.
    pub fn erase(&mut self, x: u16, y: u16) {
        let Some((&(row, col), glyph)) = self.glyphs.range(..=(y, x)).next_back() else {
            return;
        };
        if row == y && x - col < glyph.width {
            self.glyphs.remove(&(row, col));
        }
    }
    fn insert(&mut self, x: i32, y: i32, text: &str, width: usize, brush: Brush) {
        if x < 0
            || y < 0
            || y >= i32::from(self.height)
            || width == 0
            || (x as usize).saturating_add(width) > usize::from(self.width)
        {
            return;
        }
        let (x, y) = (x as u16, y as u16);
        for cell in x..x + width as u16 {
            self.erase(cell, y);
        }
        self.glyphs.insert(
            (y, x),
            Glyph {
                text: text.to_owned(),
                width: width as u16,
                brush,
            },
        );
    }
    fn line_text(&mut self, mut x: i32, y: i32, text: &str, brush: Brush, transparent: bool) {
        if y < 0 || y >= i32::from(self.height) {
            return;
        }
        for cluster in text.graphemes(true) {
            if x >= i32::from(self.width) {
                break;
            }
            if cluster.contains(char::is_control) {
                continue;
            }
            let w = cluster.width();
            if !transparent || cluster != " " {
                self.insert(x, y, cluster, w, brush);
            }
            x = x.saturating_add(w as i32);
        }
    }
    pub fn text(&mut self, x: i32, y: i32, text: &str, brush: impl Into<Brush>) -> &mut Self {
        let brush = brush.into();
        for (i, line) in text.lines().enumerate() {
            self.line_text(x, y.saturating_add(i as i32), line, brush, false);
        }
        self
    }
    pub fn overlay(&mut self, x: i32, y: i32, layer: &Canvas) -> &mut Self {
        for (&(row, col), glyph) in &layer.glyphs {
            self.insert(
                x.saturating_add(col.into()),
                y.saturating_add(row.into()),
                &glyph.text,
                glyph.width.into(),
                glyph.brush,
            );
        }
        self
    }
    /// Recolor only a particular glyph, leaving its position and advance intact.
    pub fn tint(&mut self, symbol: &str, brush: impl Into<Brush>) -> &mut Self {
        let brush = brush.into();
        for g in self.glyphs.values_mut().filter(|g| g.text == symbol) {
            g.brush = brush;
        }
        self
    }
    /// Compute colors from coordinates and glyphs without changing advances.
    /// Use this for multi-stop gradients, palettes and per-row emphasis.
    pub fn shade(&mut self, mut color: impl FnMut(u16, u16, &str, Brush) -> Brush) -> &mut Self {
        for (&(row, col), glyph) in &mut self.glyphs {
            glyph.brush = color(col, row, &glyph.text, glyph.brush);
        }
        self
    }
    /// Extract a viewport. Wide characters straddling an edge are omitted.
    pub fn crop(&self, left: u16, top: u16, width: u16, height: u16) -> Self {
        let mut cut = Self::new(width, height);
        cut.overlay(-i32::from(left), -i32::from(top), self);
        cut
    }
    /// Draw a polyline in signed cell coordinates.
    pub fn path(
        &mut self,
        vertices: &[(i32, i32)],
        symbol: char,
        brush: impl Into<Brush>,
    ) -> &mut Self {
        let brush = brush.into();
        for pair in vertices.windows(2) {
            self.line(pair[0], pair[1], symbol, brush);
        }
        self
    }
    pub fn line(
        &mut self,
        from: (i32, i32),
        to: (i32, i32),
        symbol: char,
        brush: impl Into<Brush>,
    ) -> &mut Self {
        let brush = brush.into();
        let text = symbol.to_string();
        if text.width() == 1 && !symbol.is_control() {
            points(self.width.into(), self.height.into(), from, to, |x, y| {
                self.insert(x, y, &text, 1, brush)
            });
        }
        self
    }
    /// Outline with inclusive corners. Use a one-cell glyph for the stroke.
    pub fn rect(
        &mut self,
        a: (i32, i32),
        b: (i32, i32),
        symbol: char,
        brush: impl Into<Brush>,
    ) -> &mut Self {
        let brush = brush.into();
        let c = (a.0, b.1);
        let d = (b.0, a.1);
        self.line(a, c, symbol, brush)
            .line(c, b, symbol, brush)
            .line(b, d, symbol, brush)
            .line(d, a, symbol, brush)
    }
    pub fn paint(&self, p: &mut Painter<'_>, x: u16, y: usize) {
        self.runs(|col, row, w, text, brush| {
            let Some(x) = x.checked_add(col) else {
                return;
            };
            if x >= p.width() || y.saturating_add(row.into()) >= p.height() {
                return;
            }
            let rect = Cells::new(x, y + usize::from(row), w, 1);
            let t = p.theme();
            if let Some(bg) = brush.background
                && !(t.background == 0 && t.foreground == 0xffffff)
            {
                p.fill(rect, bg.resolve(t));
            }
            p.write(
                rect,
                text,
                brush.foreground.resolve(t),
                brush.bold,
                Align::Start,
            );
        });
    }
    // Consecutive ASCII cells of the same style cross the bridge as one run.
    fn runs(&self, mut emit: impl FnMut(u16, u16, u16, &str, Brush)) {
        let mut glyphs = self.glyphs.iter().peekable();
        while let Some((&(row, x), g)) = glyphs.next() {
            let mut w = g.width;
            if !g.text.is_ascii() {
                emit(x, row, w, &g.text, g.brush);
                continue;
            }
            let mut run = g.text.clone();
            while let Some((&(r, c), next)) = glyphs.peek().copied() {
                if r != row || c != x + w || next.brush != g.brush || !next.text.is_ascii() {
                    break;
                }
                run.push_str(&next.text);
                w += next.width;
                glyphs.next();
            }
            emit(x, row, w, &run, g.brush);
        }
    }
}
impl From<&str> for Canvas {
    fn from(source: &str) -> Self {
        Self::parse(source, Tone::Accent)
    }
}
impl From<String> for Canvas {
    fn from(source: String) -> Self {
        Self::from(source.as_str())
    }
}

// Clip before walking. Even a line with endpoints at opposite i32 extremes
// visits at most max(width, height) pixels.
pub(super) fn points(w: i32, h: i32, a: (i32, i32), b: (i32, i32), mut emit: impl FnMut(i32, i32)) {
    if w <= 0 || h <= 0 {
        return;
    }
    let (x, y) = (f64::from(a.0), f64::from(a.1));
    let (dx, dy) = (f64::from(b.0) - x, f64::from(b.1) - y);
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-dx, x),
        (dx, f64::from(w - 1) - x),
        (-dy, y),
        (dy, f64::from(h - 1) - y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return;
            }
        } else if p < 0.0 {
            lo = lo.max(q / p);
        } else {
            hi = hi.min(q / p);
        }
    }
    if hi < lo {
        return;
    }
    let at = |t: f64| {
        (
            ((x + dx * t).round() as i32).clamp(0, w - 1),
            ((y + dy * t).round() as i32).clamp(0, h - 1),
        )
    };
    let (mut x, mut y) = at(lo);
    let (end_x, end_y) = at(hi);
    let dx = (end_x - x).abs();
    let dy = -(end_y - y).abs();
    let sx = if x < end_x { 1 } else { -1 };
    let sy = if y < end_y { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        emit(x, y);
        if x == end_x && y == end_y {
            break;
        }
        let twice = err * 2;
        if twice >= dy {
            err += dy;
            x += sx;
        }
        if twice <= dx {
            err += dx;
            y += sy;
        }
    }
}
