use crate::{Align, Field, Session, Tone, component::*, grid::Cells, layout::Block};
use std::rc::Rc;
use unicode_width::UnicodeWidthStr;

/// A text status and an optional looping glyph. The status stays static
/// and is exposed once to assistive technologies, independent of the frames.
pub fn spinner(label: &str) -> Spinner {
    Spinner {
        label: label.to_owned(),
        symbols: Rc::default(),
        interval: 120,
        tone: Tone::Accent,
    }
    .frames(["|", "/", "—", "\\"])
}
pub struct Spinner {
    label: String,
    symbols: Rc<[String]>,
    interval: u32,
    tone: Tone,
}
impl Spinner {
    pub fn frames(mut self, symbols: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.symbols = symbols
            .into_iter()
            .map(Into::into)
            .filter(|g: &String| g.width() > 0 && !g.contains(char::is_control))
            .collect::<Vec<_>>()
            .into();
        self
    }
    pub fn interval(mut self, ms: u32) -> Self {
        self.interval = ms.clamp(16, 86_400_000);
        self
    }
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}
impl From<Spinner> for Block {
    fn from(s: Spinner) -> Block {
        widget(s)
    }
}
impl Widget for Spinner {
    fn measure(&self, _: &Context<'_>) -> usize {
        1
    }
    fn describe(&self, _: &Session, _: Option<&Field>, _: &State) -> String {
        self.label.clone()
    }
    fn draw(&self, _: &Context<'_>, p: &mut Painter<'_>) {
        let w = self.symbols.iter().map(|g| g.width()).max().unwrap_or(0);
        if w == 0 || w + 2 >= usize::from(p.width()) {
            p.text(0, 0, &self.label, self.tone);
            return;
        }
        let rect = Cells::new(0, 0, w as u16, 1);
        let tone = self.tone;
        p.text(rect.w + 1, 0, &self.label, Tone::Foreground);
        #[cfg(feature = "motion")]
        if self.symbols.len() > 1 {
            use crate::animation::{Animation, Repeat};
            let symbols = self.symbols.clone();
            let interval = self.interval;
            let timeline = Animation::new(interval.saturating_mul(symbols.len() as u32))
                .repeat(Repeat::Loop)
                .interval(interval);
            p.animate_in(rect, timeline, move |p, t| {
                let i = if t.reduced {
                    0
                } else {
                    (t.elapsed_ms / u64::from(interval)) % symbols.len() as u64
                };
                p.write(
                    p.bounds(),
                    &symbols[i as usize],
                    p.color(tone),
                    true,
                    Align::Center,
                );
            });
            return;
        }
        p.write(rect, &self.symbols[0], p.color(tone), true, Align::Center);
    }
}

#[cfg(feature = "motion")]
mod counter {
    use super::*;
    use crate::animation::Tween;

    /// Semantic text updates immediately. Only the numeric display interpolates.
    pub fn animated_number(
        label: &str,
        source: impl Fn(&Session) -> i32 + 'static,
        tween: Tween,
    ) -> Block {
        widget(Counter {
            label: label.into(),
            source: Box::new(source),
            tween,
        })
    }
    struct Counter {
        label: String,
        source: Box<dyn Fn(&Session) -> i32>,
        tween: Tween,
    }
    impl Widget for Counter {
        fn measure(&self, _: &Context<'_>) -> usize {
            1
        }
        fn describe(&self, s: &Session, _: Option<&Field>, _: &State) -> String {
            format!("{} {}", self.label, (self.source)(s))
        }
        fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
            let target = (self.source)(ctx.session);
            let label = self.label.clone();
            p.tween(target as f32, self.tween, move |p, n| {
                let value = if n == target as f32 {
                    target
                } else {
                    n.round() as i32
                };
                let digits = value.to_string();
                let w = p.width().saturating_sub(digits.len() as u16 + 1);
                p.write(
                    Cells::new(0, 0, w, 1),
                    &label,
                    p.theme().foreground,
                    false,
                    Align::Start,
                );
                p.write(p.bounds(), &digits, p.theme().foreground, true, Align::End);
            });
        }
    }
}
#[cfg(feature = "motion")]
pub use counter::animated_number;
