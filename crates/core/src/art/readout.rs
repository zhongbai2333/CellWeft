use super::banner::font;
use crate::{
    Align, Field, Session, Tone,
    component::{Context, Painter, State, Widget, widget},
    grid::Cells,
    layout::{Block, Paragraph, lead},
};
use unicode_width::UnicodeWidthStr;

/// One prominent numeric reading. The four-row version reuses the banner
/// alphabet, with one ordinary, fully labelled reading in the accessibility
/// tree. Short pages, narrow containers and art-off mode use the same text.
pub struct Readout<F> {
    label: String,
    unit: String,
    number: F,
    digits: u8,
    min_rows: u16,
    tone: Tone,
}

pub fn readout<F: Fn(&Session) -> i32 + 'static>(label: &str, unit: &str, number: F) -> Readout<F> {
    let clean = |s: &str| s.replace(char::is_control, " ");
    Readout {
        label: clean(label),
        unit: clean(unit),
        number,
        digits: 3,
        min_rows: 32,
        tone: Tone::Accent,
    }
}

impl<F: Fn(&Session) -> i32> Readout<F> {
    /// Reserve the largest expected length, including any sign. Longer
    /// values fall back to text instead of clipping or dropping digits.
    pub fn digits(mut self, count: u8) -> Self {
        self.digits = count.clamp(1, 11);
        self
    }
    /// Minimum viewport height for the large reading. Space, digit count
    /// and the user's art preference are always checked independently.
    pub fn min_rows(mut self, rows: u16) -> Self {
        self.min_rows = rows;
        self
    }
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
    fn plain(&self, number: &str) -> Paragraph {
        lead(format!("{}  {number}{}", self.label, self.unit)).tone(self.tone)
    }
    fn expanded(&self, ctx: &Context<'_>, number: &str) -> bool {
        ctx.session.preferences().art
            && ctx.metrics.rows >= self.min_rows
            && ctx.available_rows >= 8
            && number.len() <= self.digits.into()
            && self
                .label
                .width()
                .max(self.unit.width() + 6 * usize::from(self.digits))
                <= usize::from(ctx.width)
    }
}

impl<F: Fn(&Session) -> i32 + 'static> Widget for Readout<F> {
    fn measure(&self, ctx: &Context<'_>) -> usize {
        let number = (self.number)(ctx.session).to_string();
        if self.expanded(ctx, &number) {
            4
        } else {
            self.plain(&number).height(ctx.width)
        }
    }
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        let number = (self.number)(ctx.session).to_string();
        if !self.expanded(ctx, &number) {
            p.paragraph(&self.plain(&number));
            return;
        }
        p.text(0, 0, &self.label, Tone::Foreground);
        // Two pixel rows fit one terminal row. Keep the lowest half-cell
        // clear as a small baseline gap, and never depend on font scaling.
        for (index, ch) in number.bytes().enumerate() {
            let bits = font(ch).expect("all signed decimal digits are in the banner alphabet");
            for (row, pair) in bits.chunks(2).enumerate() {
                for x in 0..5 {
                    let mask = 16 >> x;
                    let symbol = match (
                        pair[0] & mask != 0,
                        pair.get(1).is_some_and(|b| b & mask != 0),
                    ) {
                        (true, true) => "█",
                        (true, false) => "▀",
                        (false, true) => "▄",
                        (false, false) => continue,
                    };
                    p.text(index as u16 * 6 + x, row + 1, symbol, self.tone);
                }
            }
        }
        let x = 6 * number.len() as u16;
        p.write(
            Cells::new(x, 2, p.width() - x, 1),
            &self.unit,
            p.color(self.tone),
            true,
            Align::Start,
        );
    }
    fn describe(&self, s: &Session, _: Option<&Field>, _: &State) -> String {
        self.plain(&(self.number)(s).to_string()).text
    }
}

impl<F: Fn(&Session) -> i32 + 'static> From<Readout<F>> for Block {
    fn from(value: Readout<F>) -> Self {
        widget(value)
    }
}
