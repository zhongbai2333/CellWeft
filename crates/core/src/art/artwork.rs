use super::{Brush, Canvas};
use crate::{
    Align, Field, Session, Tone,
    component::{Context, Painter, State, Widget, widget},
    layout::Block,
};
use std::rc::Rc;

/// A clip reserves the maximum width and height across all frames. Different
/// line lengths never change the anchor. The first frame is the static poster.
#[derive(Clone, Debug)]
pub struct Sprite {
    pub(crate) frames: Rc<[Canvas]>,
    width: u16,
    height: u16,
    interval: u32,
    holds: Rc<[u32]>,
    ends: Rc<[u64]>,
    pub(crate) playback: Playback,
    play_when: Option<(String, crate::Value)>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    Loop,
    Once,
    PingPong,
    Paused,
}
impl Sprite {
    pub fn new(frames: impl IntoIterator<Item = impl Into<Canvas>>) -> Self {
        let frames = frames.into_iter().map(Into::into).collect::<Vec<_>>();
        let (width, height) = frames
            .iter()
            .fold((0, 0), |(w, h), c| (w.max(c.width()), h.max(c.height())));
        Self {
            frames: frames.into(),
            width,
            height,
            interval: 120,
            holds: Rc::default(),
            ends: Rc::default(),
            playback: Playback::Loop,
            play_when: None,
        }
    }
    pub fn interval(mut self, millis: u32) -> Self {
        self.interval = millis.clamp(16, 86_400_000);
        self.retime();
        self
    }
    /// Override individual frame durations, in milliseconds. Unspecified
    /// frames use the clip interval. Ping-pong mirrors the holds too.
    pub fn durations(mut self, milliseconds: impl IntoIterator<Item = u32>) -> Self {
        self.holds = milliseconds
            .into_iter()
            .take(self.frames.len())
            .map(|ms| ms.clamp(16, 86_400_000))
            .collect::<Vec<_>>()
            .into();
        self.retime();
        self
    }
    fn retime(&mut self) {
        if self.holds.is_empty() {
            self.ends = Rc::default();
            return;
        }
        let mut elapsed = 0u64;
        self.ends = (0..self.steps())
            .map(|i| {
                let index = self.index(i);
                elapsed += u64::from(self.holds.get(index).copied().unwrap_or(self.interval));
                elapsed
            })
            .collect::<Vec<_>>()
            .into();
    }
    fn steps(&self) -> usize {
        let n = self.frames.len();
        if self.playback == Playback::PingPong && n > 1 {
            (n - 1) * 2
        } else {
            n
        }
    }
    fn index(&self, step: usize) -> usize {
        if step < self.frames.len() {
            step
        } else {
            self.steps() - step
        }
    }
    fn end(&self, step: usize) -> u64 {
        self.ends
            .get(step)
            .copied()
            .unwrap_or_else(|| (step as u64 + 1) * u64::from(self.interval))
    }
    fn position(&self, elapsed_ms: u64) -> (usize, u32) {
        if self.frames.len() < 2 || self.playback == Playback::Paused {
            return (0, 0);
        }
        let cycle = self.end(self.steps() - 1);
        let t = match self.playback {
            Playback::Once => elapsed_ms.min(cycle - 1),
            _ => elapsed_ms % cycle,
        };
        let step = if self.ends.is_empty() {
            (t / u64::from(self.interval)) as usize
        } else {
            self.ends.partition_point(|end| *end <= t)
        };
        (self.index(step), (self.end(step) - t) as u32)
    }
    /// Bind playback to a field. When inactive, present the first frame
    /// without a timer. Activating it starts a fresh cycle.
    pub fn play_when(mut self, id: &str, value: crate::Value) -> Self {
        self.play_when = Some((id.into(), value));
        self
    }
    pub fn playback(mut self, mode: Playback) -> Self {
        self.playback = mode;
        self.retime();
        self
    }
    pub fn size(&self) -> (u16, u16) {
        (self.width, self.height)
    }
    pub fn frames(&self) -> &[Canvas] {
        &self.frames
    }
    pub fn frame_at(&self, elapsed_ms: u64) -> Option<&Canvas> {
        self.frames.get(self.position(elapsed_ms).0)
    }
    pub fn tint(mut self, symbol: &str, brush: impl Into<Brush>) -> Self {
        let brush = brush.into();
        for c in Rc::make_mut(&mut self.frames) {
            c.tint(symbol, brush);
        }
        self
    }
}
impl<T: Into<Canvas>> From<T> for Sprite {
    fn from(value: T) -> Self {
        Self::new([value])
    }
}
impl From<Sprite> for Block {
    fn from(clip: Sprite) -> Self {
        artwork().variant(clip).into()
    }
}
impl From<Canvas> for Block {
    fn from(c: Canvas) -> Self {
        artwork().variant(c).into()
    }
}

/// Responsive art. The most detailed complete variant fitting the assigned
/// width and height wins. A description makes the illustration meaningful
/// for linear readers and doubles as a visible fallback when art is off.
#[derive(Clone, Debug)]
pub struct Artwork {
    variants: Vec<Sprite>,
    align: Align,
    description: String,
}
pub type AsciiArt = Artwork;
pub type ResponsiveArt = Artwork;
pub fn artwork() -> Artwork {
    Artwork {
        variants: vec![],
        align: Align::Center,
        description: String::new(),
    }
}
pub fn ascii_art(source: impl Into<Canvas>) -> Artwork {
    artwork().variant(source)
}
pub fn sprite(frames: impl IntoIterator<Item = impl Into<Canvas>>) -> Sprite {
    Sprite::new(frames)
}

impl Artwork {
    /// Choose the widest variant that fits, breaking ties by height.
    pub fn variant(mut self, clip: impl Into<Sprite>) -> Self {
        self.variants.push(clip.into());
        self
    }
    pub fn wide(self, clip: impl Into<Sprite>) -> Self {
        self.variant(clip)
    }
    pub fn medium(self, clip: impl Into<Sprite>) -> Self {
        self.variant(clip)
    }
    pub fn compact(self, clip: impl Into<Sprite>) -> Self {
        self.variant(clip)
    }
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }
    pub fn alt(mut self, text: impl Into<String>) -> Self {
        self.description = text.into().replace(char::is_control, " ");
        self
    }
    pub fn decorative(mut self) -> Self {
        self.description.clear();
        self
    }
    pub fn tint(mut self, symbol: &str, brush: impl Into<Brush>) -> Self {
        let brush = brush.into();
        self.variants = self
            .variants
            .into_iter()
            .map(|c| c.tint(symbol, brush))
            .collect();
        self
    }
    fn select(&self, ctx: &Context<'_>) -> Option<&Sprite> {
        if !ctx.session.preferences().art {
            return None;
        }
        self.variants
            .iter()
            .filter(|c| {
                c.width > 0
                    && c.height > 0
                    && c.width <= ctx.width
                    && usize::from(c.height) <= ctx.available_rows
            })
            .max_by_key(|c| c.size())
    }
}
impl Widget for Artwork {
    fn measure(&self, ctx: &Context<'_>) -> usize {
        self.select(ctx).map_or_else(
            || {
                if self.description.is_empty() {
                    0
                } else {
                    crate::grid::wrap(&self.description, usize::from(ctx.width)).len()
                }
            },
            |c| c.height.into(),
        )
    }
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        if let Some(clip) = self.select(ctx) {
            let free = ctx.width - clip.width;
            let x = match self.align {
                Align::Start => 0,
                Align::Center => free / 2,
                Align::End => free,
            };
            #[cfg(feature = "motion")]
            if clip.frames.len() > 1
                && clip.playback != Playback::Paused
                && clip.play_when.as_ref().is_none_or(|(id, v)| {
                    ctx.session
                        .form()
                        .get(id)
                        .and_then(|f| f.control.value())
                        .as_ref()
                        == Some(v)
                })
            {
                use crate::animation::{Animation, Repeat};
                let clip = clip.clone();
                let (repeat, duration) = match clip.playback {
                    Playback::Once => (Repeat::Once, clip.end(clip.frames.len() - 2)),
                    _ => (Repeat::Loop, clip.end(clip.steps() - 1)),
                };
                let animation = Animation::new(duration.min(u32::MAX.into()) as u32).repeat(repeat);
                let rect = crate::grid::Cells::new(x, 0, clip.width, clip.height.into());
                p.schedule_in(rect, animation, move |layer, sample| {
                    let elapsed = if sample.reduced {
                        0
                    } else if sample.finished {
                        duration
                    } else {
                        sample.elapsed_ms
                    };
                    let (index, next) = clip.position(elapsed);
                    clip.frames[index].paint(layer, 0, 0);
                    next
                });
                return;
            }
            if let Some(poster) = clip.frames.first() {
                poster.paint(p, x, 0);
            }
        } else {
            for (i, line) in crate::grid::wrap(&self.description, ctx.width.into())
                .into_iter()
                .enumerate()
            {
                p.text(0, i, line, Tone::Foreground);
            }
        }
    }
    fn describe(&self, _: &Session, _: Option<&Field>, _: &State) -> String {
        self.description.clone()
    }
}
impl From<Artwork> for Block {
    fn from(art: Artwork) -> Self {
        widget(art)
    }
}
