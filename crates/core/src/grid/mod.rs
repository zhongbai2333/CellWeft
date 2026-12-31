//! Device-independent TUI display list. Coordinates are **character cells**.
//! The terminal clips this same document to a viewport. Other hosts paint it
//! in a scroll view and expose the regions as real accessibility elements.
#[cfg(feature = "components")]
mod extensions;
#[cfg(feature = "components")]
pub use extensions::Painter;
#[cfg(feature = "motion")]
mod animation;
mod easing;
mod entrance;
mod navigation;
pub use entrance::{EntranceCue, EntranceSample};
mod timing;
#[cfg(any(feature = "overlays", feature = "motion"))]
mod window;
#[cfg(feature = "motion")]
pub use navigation::Transitions;
pub use navigation::{TransitionCue, TransitionKind, TransitionSample, WindowFade};
#[cfg(feature = "motion")]
mod transitions;
pub use timing::{Damage, FrameTime, Layer};
#[cfg(feature = "components")]
mod buttons;
mod controls;
mod cues;
mod document;
mod lines;
#[cfg(feature = "overlays")]
mod overlays;
#[cfg(feature = "overlays")]
pub use overlays::OverlayFrame;
mod panes;
mod prose;
mod surface;
pub use panes::Panes;
pub use surface::{Arrow, Event, Surface};

use crate::{Align, Intent, Notice, Progress, Theme};
use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// The host measures a cell after applying system text scaling. Minimum target
/// dimensions are rounded *up*, independently on each axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Metrics {
    pub cols: u16,
    pub rows: u16,
    pub min_w: u16,
    pub min_h: u16,
}

impl Metrics {
    pub fn pointer(cols: u16, rows: u16) -> Self {
        Self {
            cols,
            rows,
            min_w: 1,
            min_h: 1,
        }
    }
    pub fn touch(cols: u16, rows: u16) -> Self {
        Self {
            cols,
            rows,
            min_w: 6,
            min_h: 2,
        }
    }
    pub(crate) fn normalized(self) -> Self {
        let w = self.min_w.clamp(1, 8);
        Self {
            cols: self.cols.max((w * 2).max(12)),
            rows: self.rows.max(6),
            min_w: w,
            min_h: self.min_h.clamp(1, 4),
        }
    }
    pub fn touch_mode(self) -> bool {
        self.min_w > 1 || self.min_h > 1
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Cells {
    pub x: u16,
    pub y: usize,
    pub w: u16,
    pub h: usize,
}
impl Cells {
    pub fn new(x: u16, y: usize, w: u16, h: usize) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(self) -> u16 {
        self.x + self.w
    }
    pub fn end(self) -> usize {
        self.y + self.h
    }
    fn sub(self, left: u16, width: u16) -> Self {
        debug_assert!(left + width <= self.w);
        Self {
            x: self.x + left,
            w: width,
            ..self
        }
    }
    fn tail(self, width: u16) -> Self {
        self.sub(self.w - width, width)
    }
    fn skip(self, left: u16) -> Self {
        self.tail(self.w.saturating_sub(left))
    }
    fn line(self, offset: usize) -> Self {
        Self {
            y: self.y + offset,
            h: 1,
            ..self
        }
    }
    pub fn contains(self, x: u16, y: usize) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.end()
    }
}

/// An empty string fills the entire rectangle. Text is an ASCII run, a
/// horizontal rule or a grapheme cluster with an explicit cell advance.
/// Hosts never re-measure a string to find where the next run starts.
#[derive(Clone, Debug, Serialize)]
pub struct Ink {
    #[serde(flatten)]
    pub rect: Cells,
    pub color: u32,
    pub text: String,
    pub bold: bool,
    /// Optional box-drawing strokes [x1, y1, x2, y2] in twelfths of the
    /// rectangle. Character terminals can always draw the original text.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub strokes: &'static [[u8; 4]],
}

/// One independently reachable target or text landmark. Stable IDs identify
/// actions, not display coordinates. No Intent needs to cross a UI bridge.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Region {
    pub id: String,
    #[serde(flatten)]
    pub rect: Cells,
    pub role: &'static str,
    /// The page or dialog title is level one. Nested sections saturate at six.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    pub label: String,
    pub value: String,
    pub help: String,
    pub checked: Option<bool>,
    /// Disclosure semantics are different from a persisted checkbox value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expanded: Option<bool>,
    /// The button opens a separate choice dialog.
    #[cfg(feature = "components")]
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub opens_dialog: bool,
    /// A composite with directional navigation can nominate a single stop
    /// in the platform Tab sequence. This does not hide other items from AT.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_stop: Option<bool>,
    pub disabled: bool,
    pub invalid: bool,
    /// Minimum, current, maximum for an adjustable range.
    pub range: Option<[i32; 3]>,
    #[serde(skip)]
    pub intent: Option<Intent>,
}
impl Region {
    fn new(
        id: impl Into<String>,
        rect: Cells,
        role: &'static str,
        label: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            rect,
            role,
            level: None,
            label: label.into(),
            value: String::new(),
            help: String::new(),
            checked: None,
            expanded: None,
            #[cfg(feature = "components")]
            opens_dialog: false,
            tab_stop: None,
            disabled: false,
            invalid: false,
            range: None,
            intent: None,
        }
    }
    fn heading(id: impl Into<String>, rect: Cells, label: &str, level: u8) -> Self {
        Self {
            level: Some(level),
            ..Self::new(id, rect, "heading", label)
        }
    }
    fn command(
        id: impl Into<String>,
        rect: Cells,
        label: impl Into<String>,
        intent: Intent,
    ) -> Self {
        Self {
            intent: Some(intent),
            ..Self::new(id, rect, "button", label)
        }
    }
    /// Convert a track cell to a rounded integer without overflow.
    pub fn at(&self, col: u16) -> Option<Intent> {
        let mut intent = self.intent.clone()?;
        if let Some([lo, _, hi]) = self.range
            && let Intent::Field { action, .. } = &mut intent
        {
            let last = i64::from(self.rect.w.saturating_sub(1)).max(1);
            let n = i64::from(col.saturating_sub(self.rect.x)).min(last);
            let value = i64::from(lo) + ((i64::from(hi) - i64::from(lo)) * n + last / 2) / last;
            *action = crate::Action::Set(crate::Value::Number(value as i32));
        }
        Some(intent)
    }
}

/// A full, scrollable document. The prefix and suffix are fixed when the
/// terminal clips it. The scrollable interval is [start, end).
#[derive(Debug, Serialize)]
pub struct Scene {
    #[cfg(feature = "motion")]
    #[serde(skip_serializing_if = "Option::is_none")]
    entrance: Option<EntranceCue>,
    #[cfg(feature = "motion")]
    #[serde(skip)]
    wordmark: Option<Cells>,
    #[cfg(feature = "motion")]
    #[serde(skip_serializing_if = "Option::is_none")]
    transition: Option<TransitionCue>,
    #[cfg(feature = "motion")]
    #[serde(skip)]
    transition_group: Option<crate::SessionToken>,
    #[cfg(feature = "motion")]
    #[serde(skip)]
    transition_origin: Option<String>,
    #[cfg(feature = "motion")]
    #[serde(skip)]
    window_fade: Option<WindowFade>,
    /// Visible modal bounds. All nodes belong to the foreground scope.
    #[cfg(feature = "overlays")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overlay: Option<OverlayFrame>,
    #[cfg(feature = "overlays")]
    #[serde(skip_serializing_if = "Option::is_none")]
    flash: Option<Flash>,
    pub version: u64,
    pub cols: u16,
    pub rows: usize,
    pub start: usize,
    pub end: usize,
    /// Number of trailing rows to place outside the scrolling body. Zero
    /// when everything fits or when pinning would obscure the page.
    pub footer: usize,
    pub scope: &'static str,
    /// Stable key for host-local scroll and accessibility restoration.
    pub page: String,
    pub can_back: bool,
    pub can_forward: bool,
    pub page_depth: usize,
    pub queued: usize,
    pub can_manage_tasks: bool,
    pub title: String,
    pub focus: String,
    pub theme: Theme,
    /// Resolved hover and pressed colors, in that order. Hosts own the
    /// contact lifetime and overlay exactly one enabled region.
    pub feedback: [u32; 2],
    #[serde(skip)]
    cues: crate::Cues,
    /// Bounds of interactive panes. A modal never exposes the underlying panes.
    pub panes: Option<Panes>,
    pub page_layout: crate::PageLayout,
    /// Priority of the page's own status, independent of a floating notice.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub status_error: bool,
    // A modal shows the page status but may retain the serial of the last
    // spoken banner. Keep cache validation independent of announcements.
    #[cfg(feature = "overlays")]
    #[serde(skip)]
    status_serial: u32,
    pub notice: Notice,
    pub task: Option<Progress>,
    pub dirty: bool,
    pub animated: bool,
    /// Delay in milliseconds until the next visible change. None means idle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_ms: Option<u32>,
    /// Independent, ordered drawing planes. These carry no actions.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<Layer>,
    #[serde(skip)]
    clock: FrameTime,
    #[serde(skip)]
    identity: crate::SessionToken,
    #[serde(skip)]
    terminal_host: bool,
    #[serde(skip)]
    terminal_entry: Option<Cells>,
    #[cfg(feature = "components")]
    #[serde(skip)]
    body_bottom: usize,
    pub ink: Vec<Ink>,
    pub nodes: Vec<Region>,
    // Last row occupied by the current validation message. Used in both
    // measurement and painting to reuse one otherwise empty separator row.
    #[serde(skip)]
    feedback_end: Option<(u16, usize)>,
    #[serde(skip)]
    metrics: Metrics,
    #[serde(skip)]
    style: crate::Style,
    #[serde(skip)]
    hierarchy: crate::Hierarchy,
    #[serde(skip)]
    revision: u64,
}

/// A viewport-pinned, pointer-transparent plane. Its ink uses local cells.
/// Zero remaining time means persistent. Expiry is independent of motion.
#[derive(Debug, Serialize)]
pub struct Flash {
    pub serial: u32,
    pub remaining_ms: u32,
    #[serde(flatten)]
    pub rect: Cells,
    pub ink: Vec<Ink>,
}

impl Scene {
    /// Hosts can support optional banners without enabling the feature.
    pub fn flash(&self) -> Option<&Flash> {
        #[cfg(feature = "overlays")]
        {
            self.flash.as_ref()
        }
        #[cfg(not(feature = "overlays"))]
        {
            None
        }
    }
    /// Include the measured viewport and resolved style when inspecting
    /// breakpoints, without sending them in every frame on mobile or Web.
    pub fn diagnostic(&self) -> impl Serialize + '_ {
        #[derive(Serialize)]
        struct Diagnostic<'a> {
            #[serde(flatten)]
            scene: &'a Scene,
            viewport: Metrics,
            style: &'a crate::Style,
            cues: crate::Cues,
        }
        Diagnostic {
            scene: self,
            viewport: self.metrics,
            style: &self.style,
            cues: self.cues,
        }
    }

    /// The resolved interaction vocabulary for host-local soft keys.
    pub fn cues(&self) -> crate::Cues {
        self.cues
    }

    /// A press can only finish in the viewport that accepted its start.
    pub fn viewport(&self) -> Metrics {
        self.metrics
    }
    pub fn matches_viewport(&self, metrics: Metrics) -> bool {
        self.metrics == metrics.normalized()
    }

    /// Value cells for the focused inline terminal editor. The interactive
    /// region may also include a label, focus marker, padding and frame.
    /// Window hosts mount their own editor instead.
    pub fn terminal_entry(&self) -> Option<Cells> {
        self.terminal_entry
    }

    pub fn region(&self, id: &str) -> Option<&Region> {
        self.nodes.iter().find(|r| r.id == id)
    }

    fn fill(&mut self, rect: Cells, color: u32) {
        if rect.w > 0 && rect.h > 0 {
            self.ink.push(Ink {
                rect,
                color,
                text: String::new(),
                bold: false,
                strokes: &[],
            });
        }
    }
    fn put(&mut self, rect: Cells, text: &str, color: u32) {
        self.write(rect, text, color, false, Align::Start)
    }

    fn rule(&mut self, rect: Cells) {
        if self.style.symbols.rule != ' ' {
            self.put(
                rect,
                &self.style.symbols.rule.to_string().repeat(rect.w.into()),
                self.theme.line,
            );
        }
    }

    fn strong(&mut self, rect: Cells, text: &str, color: u32) {
        self.write(rect, text, color, true, Align::Start)
    }
    fn center(&mut self, rect: Cells, text: &str, color: u32) {
        self.write(rect, text, color, true, Align::Center)
    }
    fn write(&mut self, rect: Cells, text: &str, color: u32, bold: bool, align: Align) {
        if rect.w == 0 || rect.h == 0 {
            return;
        }
        let y = rect.y;
        let max = usize::from(rect.w);
        let full: usize = text.graphemes(true).map(UnicodeWidthStr::width).sum();
        let clipped = full > max;
        let spare = max.saturating_sub(full) as u16;
        let mut x = rect.x
            + match align {
                Align::Start => 0,
                Align::Center => spare / 2,
                Align::End => spare,
            };
        let limit = rect.right() - u16::from(clipped);
        let mut ascii = String::new();
        let flush = |ink: &mut Vec<Ink>, ascii: &mut String, x: u16| {
            if !ascii.is_empty() {
                let w = ascii.len() as u16;
                ink.push(Ink {
                    rect: Cells::new(x - w, y, w, rect.h),
                    color,
                    text: std::mem::take(ascii),
                    bold,
                    strokes: &[],
                });
            }
        };
        for glyph in text.graphemes(true) {
            let width = glyph.width();
            if width == 0 || glyph.chars().any(char::is_control) {
                continue;
            }
            if width > usize::from(limit - x) {
                break;
            }
            if glyph.is_ascii() && width == 1 {
                ascii.push_str(glyph);
            } else {
                flush(&mut self.ink, &mut ascii, x);
                // One rule across a whole monitor costs a single drawing
                // operation. Keep the repeated glyphs for Ratatui.
                if x > rect.x
                    && matches!(glyph, "─" | "━" | "═" | "■" | "▪")
                    && let Some(last) = self.ink.last_mut()
                    && last.rect.right() == x
                    && last.rect.y == rect.y
                    && last.color == color
                    && last.text.starts_with(glyph)
                {
                    last.text.push_str(glyph);
                    last.rect.w += 1;
                    x += 1;
                    continue;
                }
                self.ink.push(Ink {
                    rect: Cells::new(x, y, width as u16, rect.h),
                    color,
                    text: glyph.to_owned(),
                    bold,
                    strokes: lines::strokes(glyph),
                });
            }
            x += width as u16;
        }
        flush(&mut self.ink, &mut ascii, x);
        if clipped {
            self.ink.push(Ink {
                rect: Cells::new(limit, y, 1, rect.h),
                color,
                text: "…".into(),
                bold,
                strokes: &[],
            });
        }
    }

    fn paragraph(&mut self, x: u16, y: usize, w: u16, text: &str, color: u32) -> usize {
        let mut line = 0;
        for s in wrap(text, usize::from(w)) {
            self.put(Cells::new(x, y + line, w, 1), s, color);
            line += 1;
        }
        line
    }
}

/// Break on graphemes, respecting explicit empty lines and indentation.
pub(crate) fn wrap(text: &str, width: usize) -> Vec<&str> {
    let mut result = Vec::new();
    for line in text.split('\n') {
        let (mut start, mut used) = (0, 0);
        let mut last = (0, 0, false);
        let mut token_len = 0;
        for (i, g) in line.grapheme_indices(true) {
            let advance = g.width();
            let word = g.len() == 1 && g.as_bytes()[0].is_ascii_alphanumeric();
            if used + advance > width && i > start {
                // Avoid an isolated Chinese stop at the start of the next
                // line or an opening quotation mark at the previous end.
                let pair = (last.2 || "。，、！？：；）】》」』”’".contains(g))
                    && last.0 > start
                    && last.1 + advance <= width;
                // Keep short IDs and labels such as EPUB together when they
                // fit. Long tokens still break on grapheme boundaries.
                let grouped = token_len > 0
                    && i - token_len > start
                    && (word || pair)
                    && token_len
                        + if word {
                            line[i..]
                                .bytes()
                                .take(width + 1 - token_len)
                                .take_while(u8::is_ascii_alphanumeric)
                                .count()
                        } else {
                            advance
                        }
                        <= width;
                let (split, carried) = if grouped {
                    (i - token_len, token_len)
                } else if pair {
                    (last.0, last.1)
                } else {
                    (i, 0)
                };
                result.push(&line[start..split]);
                start = split;
                used = carried;
            }
            token_len = if word { token_len + 1 } else { 0 };
            last = (i, advance, "（【《「『“‘".contains(g));
            used += advance;
        }
        result.push(&line[start..]);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::wrap;
    use unicode_width::UnicodeWidthStr;

    #[test]
    fn wrap_preserves_indents_pairs_and_graphemes() {
        assert_eq!(wrap("正文字号。", 8), ["正文字", "号。"]);
        assert_eq!(wrap("正文《海》", 6), ["正文", "《海》"]);
        assert_eq!(wrap("试试「海」或 71003", 15), ["试试「海」或 ", "71003"]);
        assert_eq!(wrap("示例 71003。", 10), ["示例 ", "71003。"]);
        assert_eq!(wrap("导出 EPUB", 8), ["导出 ", "EPUB"]);
        assert_eq!(wrap("格式 TXT。", 8), ["格式 ", "TXT。"]);
        assert_eq!(wrap("长 1234567890", 5), ["长 12", "34567", "890"]);
        for width in 2..=24 {
            let mixed = "🌊 71003 窗口1280×720，5–64章。00123 4567";
            let rows = wrap(mixed, width);
            assert_eq!(rows.concat(), mixed);
            assert!(rows.iter().all(|row| row.width() <= width));
        }
        let text = "　　海边e\u{301}👩‍👩‍👧‍👦，来信。";
        for width in 2..=24 {
            let lines = wrap(text, width);
            assert_eq!(lines.concat(), text);
            assert!(lines.iter().all(|line| line.width() <= width));
        }
        assert_eq!(wrap("甲\n\n 乙\n", 4), ["甲", "", " 乙", ""]);
    }
}
