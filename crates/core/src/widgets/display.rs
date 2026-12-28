use crate::{Align, Field, Session, Tone, component::*, grid::Cells, layout::Block};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// One style run. Each span is segmented on visible grapheme boundaries.
#[derive(Clone, Debug)]
pub struct Span {
    text: String,
    tone: Tone,
    bold: bool,
}
impl Span {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text
                .into()
                .replace(|c: char| c != '\n' && c.is_control(), " "),
            tone: Tone::Foreground,
            bold: false,
        }
    }
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
}
struct Rich(Vec<Span>);
impl Rich {
    fn flow(&self, width: u16, mut draw: impl FnMut(Cells, &Span, &str)) -> usize {
        let mut x = 0;
        let mut y = 0;
        for span in &self.0 {
            let mut start = 0;
            let mut left = x;
            for (i, g) in span.text.grapheme_indices(true) {
                let n = g.width().min(usize::from(width)) as u16;
                if g == "\n" || x > width - n {
                    if x > left {
                        draw(Cells::new(left, y, x - left, 1), span, &span.text[start..i]);
                    }
                    y += 1;
                    x = 0;
                    left = 0;
                    start = i;
                    if g == "\n" {
                        start += 1;
                        continue;
                    }
                }
                x += n;
            }
            if x > left {
                draw(Cells::new(left, y, x - left, 1), span, &span.text[start..]);
            }
        }
        y + 1
    }
}
impl Widget for Rich {
    fn measure(&self, ctx: &Context<'_>) -> usize {
        self.flow(ctx.width, |_, _, _| {})
    }
    fn draw(&self, _: &Context<'_>, p: &mut Painter<'_>) {
        self.flow(p.width(), |rect, span, text| {
            p.write(rect, text, p.color(span.tone), span.bold, Align::Start)
        });
    }
    fn describe(&self, _: &Session, _: Option<&Field>, _: &State) -> String {
        self.0.iter().map(|s| s.text.as_str()).collect()
    }
}
pub fn rich_text(spans: impl IntoIterator<Item = Span>) -> Block {
    widget(Rich(spans.into_iter().collect()))
}
/// A deliberately small plain-text Markdown view: headings, bullets, inline
/// strong emphasis and fenced code. HTML, links and scripts remain literal.
pub fn markdown(source: &str) -> Block {
    let mut parts = Vec::new();
    let mut code = false;
    for line in source.lines() {
        if line.starts_with("\u{60}\u{60}\u{60}") {
            code = !code;
            continue;
        }
        if !parts.is_empty() {
            parts.push(Span::new("\n"));
        }
        if code {
            parts.push(Span::new(line).tone(Tone::Positive));
            continue;
        }
        let clean = line.trim_start_matches('#');
        if clean.len() != line.len() && clean.starts_with(' ') {
            parts.push(Span::new(clean.trim_start()).tone(Tone::Accent).bold());
            continue;
        }
        let mut rest = line;
        if let Some(text) = line.strip_prefix("- ") {
            parts.push(Span::new("• ").tone(Tone::Accent));
            rest = text;
        }
        while let Some((left, marked)) = rest.split_once("**") {
            let Some((bold, tail)) = marked.split_once("**") else {
                break;
            };
            parts.push(Span::new(left));
            parts.push(Span::new(bold).bold());
            rest = tail;
        }
        parts.push(Span::new(rest));
    }
    rich_text(parts)
}
pub fn code_block(source: &str) -> Block {
    let mut parts = Vec::new();
    for (i, line) in source.lines().enumerate() {
        let prefix = if i == 0 { "" } else { "\n" };
        parts.push(Span::new(format!("{prefix}{:>3} │ ", i + 1)).tone(Tone::Muted));
        parts.push(Span::new(line.replace('\t', "    ")).tone(Tone::Positive));
    }
    crate::layout::frame(rich_text(parts)).into()
}

struct Caption<F>(F, Tone);
impl<F: Fn(&Session) -> String + 'static> Widget for Caption<F> {
    fn measure(&self, ctx: &Context<'_>) -> usize {
        let s = (self.0)(ctx.session);
        if s.is_empty() {
            0
        } else {
            Rich(vec![Span::new(s)]).flow(ctx.width, |_, _, _| {})
        }
    }
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        Rich(vec![Span::new((self.0)(ctx.session)).tone(self.1)]).draw(ctx, p)
    }
    fn describe(&self, s: &Session, _: Option<&Field>, _: &State) -> String {
        (self.0)(s)
    }
}
/// A wrapping, read-only value derived from the current draft. Keep callbacks pure.
pub fn caption(tone: Tone, text: impl Fn(&Session) -> String + 'static) -> Block {
    widget(Caption(text, tone))
}
pub fn badge(title: &str, tone: Tone) -> Block {
    rich_text([Span::new(title).bold().tone(tone)])
}
/// Contextual help is also available on touch and keyboard focus.
pub fn tooltip(id: &str, text: &str) -> Block {
    let (id, text) = (id.to_owned(), text.to_owned());
    caption(Tone::Muted, move |s| {
        if s.form().focus_id() == Some(&id) {
            text.clone()
        } else {
            String::new()
        }
    })
}

/// A 0..100 meter. The numeric value is always present in the semantic tree.
pub struct ProgressBar {
    #[cfg(feature = "motion")]
    animation: Option<crate::animation::Tween>,
    title: String,
    source: Box<dyn Fn(&Session) -> u8>,
    tone: Tone,
}
pub fn progress(title: &str, percent: u8) -> ProgressBar {
    progress_with(title, move |_| percent)
}
pub fn progress_with(title: &str, source: impl Fn(&Session) -> u8 + 'static) -> ProgressBar {
    ProgressBar {
        #[cfg(feature = "motion")]
        animation: None,
        title: title.into(),
        source: Box::new(source),
        tone: Tone::Positive,
    }
}
impl ProgressBar {
    #[cfg(feature = "motion")]
    pub fn animate(mut self, tween: crate::animation::Tween) -> Self {
        self.animation = Some(tween);
        self
    }
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
    fn percent(&self, s: &Session) -> u8 {
        (self.source)(s).min(100)
    }
}
impl From<ProgressBar> for Block {
    fn from(bar: ProgressBar) -> Block {
        widget(bar)
    }
}
impl Widget for ProgressBar {
    fn measure(&self, _: &Context<'_>) -> usize {
        if self.title.is_empty() { 1 } else { 2 }
    }
    fn describe(&self, s: &Session, _: Option<&Field>, _: &State) -> String {
        format!("{} {}%", self.title, self.percent(s))
    }
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        if !self.title.is_empty() {
            p.text(0, 0, &self.title, Tone::Foreground);
        }
        let value = self.percent(ctx.session);
        let tone = self.tone;
        #[cfg(feature = "motion")]
        if let Some(tween) = self.animation {
            p.tween(f32::from(value), tween, move |p, v| {
                meter(p, v.round().clamp(0., 100.) as u8, tone)
            });
            return;
        }
        meter(p, value, tone)
    }
}
fn meter(p: &mut Painter<'_>, value: u8, tone: Tone) {
    let y = p.height() - 1;
    if p.width() < 6 {
        p.text(0, y, &format!("{value}%"), tone);
        return;
    }
    let w = p.width() - 5;
    let mark = (u32::from(w) * u32::from(value) / 100) as u16;
    let [empty, full] = p.cues().meter;
    p.text(0, y, &full.to_string().repeat(mark.into()), tone);
    p.text(
        mark,
        y,
        &empty.to_string().repeat((w - mark).into()),
        Tone::Muted,
    );
    p.write(
        Cells::new(w, y, 5, 1),
        &format!("{value}%"),
        p.color(tone),
        true,
        Align::End,
    );
}

/// A fixed number of plot rows, or a bounded share of the remaining
/// viewport. A chart below the fold always retains its minimum height.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChartHeight {
    min: u16,
    max: u16,
    reserve: u16,
}
impl ChartHeight {
    pub fn fit(min: u16, max: u16) -> Self {
        Self {
            min,
            max,
            reserve: 0,
        }
        .bounded(1)
    }
    /// Keep space for a legend or a following group, in character rows.
    pub fn reserve(mut self, rows: u16) -> Self {
        self.reserve = rows;
        self
    }
    fn bounded(self, floor: u16) -> Self {
        let min = self.min.clamp(floor, 128);
        Self {
            min,
            max: self.max.clamp(min, 128),
            ..self
        }
    }
}
impl From<u16> for ChartHeight {
    fn from(height: u16) -> Self {
        Self::fit(height, height)
    }
}

struct Series {
    #[cfg(feature = "art")]
    line: bool,
    name: String,
    values: Vec<i32>,
    height: ChartHeight,
    tone: Tone,
}
/// Downsample using the highest value in each bucket. Include zero in bar charts.
pub fn sparkline(label: &str, values: impl IntoIterator<Item = i32>, tone: Tone) -> Block {
    widget(Series {
        #[cfg(feature = "art")]
        line: false,
        name: label.into(),
        values: values.into_iter().collect(),
        height: 1.into(),
        tone,
    })
}
pub fn bar_chart(
    label: &str,
    values: impl IntoIterator<Item = i32>,
    height: impl Into<ChartHeight>,
    tone: Tone,
) -> Block {
    widget(Series {
        #[cfg(feature = "art")]
        line: false,
        name: label.into(),
        values: values.into_iter().collect(),
        height: height.into().bounded(2),
        tone,
    })
}
/// Connect samples on a two-by-four dot grid, with a textual alternative.
/// A single sample is rendered as a dot.
#[cfg(feature = "art")]
pub fn line_chart(
    label: &str,
    values: impl IntoIterator<Item = i32>,
    height: impl Into<ChartHeight>,
    tone: Tone,
) -> Block {
    widget(Series {
        line: true,
        name: label.into(),
        values: values.into_iter().collect(),
        height: height.into().bounded(1),
        tone,
    })
}
impl Widget for Series {
    fn measure(&self, ctx: &Context<'_>) -> usize {
        let available = ctx
            .remaining_rows
            .saturating_sub(usize::from(self.height.reserve) + 1);
        available.clamp(self.height.min.into(), self.height.max.into()) + 1
    }
    fn describe(&self, _: &Session, _: Option<&Field>, _: &State) -> String {
        let Some(last) = self.values.last() else {
            return format!("{}，暂无数据", self.name);
        };
        format!(
            "{}，共 {} 项，最小 {}，最大 {}，最新 {last}",
            self.name,
            self.values.len(),
            self.values.iter().min().unwrap(),
            self.values.iter().max().unwrap()
        )
    }
    fn draw(&self, _: &Context<'_>, p: &mut Painter<'_>) {
        let Some(last) = self.values.last() else {
            p.text(0, 0, "暂无数据", Tone::Muted);
            return;
        };
        p.text(0, 0, &format!("{}  {last}", self.name), Tone::Foreground);
        let height = p.height() - 1;
        let mut lo = *self.values.iter().min().unwrap();
        let mut hi = *self.values.iter().max().unwrap();
        #[cfg(feature = "art")]
        if self.line {
            let mut plot = crate::art::BrailleCanvas::new(p.width(), height as u16);
            let right = plot.pixel_width() - 1;
            let bottom = plot.pixel_height() - 1;
            let span = i64::from(hi) - i64::from(lo);
            let mut prev = None;
            for (i, &v) in self.values.iter().enumerate() {
                let x = (i as u64 * right as u64 / (self.values.len() - 1).max(1) as u64) as i32;
                let y = if span == 0 {
                    bottom / 2
                } else {
                    ((i64::from(hi) - i64::from(v)) * i64::from(bottom) / span) as i32
                };
                if let Some(a) = prev {
                    plot.line(a, (x, y));
                } else {
                    plot.pixel(x, y, true);
                }
                prev = Some((x, y));
            }
            plot.canvas(self.tone).paint(p, 0, 1);
            return;
        }
        if height > 1 {
            lo = lo.min(0);
            hi = hi.max(0);
        }
        let levels = (height * 8) as i64;
        let scale = |v: i32| {
            let span = i64::from(hi) - i64::from(lo);
            if span == 0 {
                4
            } else {
                (i64::from(v) - i64::from(lo)) * (levels - 1) / span + 1
            }
        };
        let count = self.values.len().min(p.width().into());
        let chars = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
        for i in 0..count {
            let data =
                &self.values[i * self.values.len() / count..(i + 1) * self.values.len() / count];
            let n = scale(*data.iter().max().unwrap());
            for j in 0..height {
                let ch = chars[(n - j as i64 * 8).clamp(0, 8) as usize];
                if ch != ' ' {
                    p.text(i as u16, height - j, &ch.to_string(), self.tone);
                }
            }
        }
    }
}
