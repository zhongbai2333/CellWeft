//! Optional transient UI. Commands stay in Rust, and no transient state is
//! included in the saved document or in navigation history.
use crate::{Art, Entry, Intent, Tone, dialog::Decision};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    /// Anchor choices to their field, center other dialogs, dock on small screens.
    #[default]
    Auto,
    Anchor,
    Center,
    Bottom,
    /// Always use the scrollable full-page presentation.
    Page,
}

/// Content width excludes the border. Height is determined by the actual text,
/// targets and available rows. A panel that cannot fit falls back to a page.
#[derive(Clone, Copy, Debug)]
pub struct OverlayStyle {
    pub placement: Placement,
    pub width: u16,
    pub compact_at: u16,
    /// Percentage of background tint applied to the inactive page.
    pub dim: u8,
    pub border: Tone,
    pub padding: u16,
}
impl Default for OverlayStyle {
    fn default() -> Self {
        Self {
            placement: Placement::Auto,
            width: 44,
            compact_at: 54,
            dim: 55,
            border: Tone::Accent,
            padding: 1,
        }
    }
}
impl OverlayStyle {
    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }
    pub fn width(mut self, cols: u16) -> Self {
        self.width = cols;
        self
    }
    pub fn dim(mut self, percent: u8) -> Self {
        self.dim = percent.min(100);
        self
    }
}

/// A single modal decision. Commands are private to the choices of this
/// particular popup. They are resolved by the regular form button handler.
#[derive(Debug)]
pub struct Popup {
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) items: Vec<Entry>,
    pub(crate) style: Option<OverlayStyle>,
    pub(crate) selected: usize,
}
impl Popup {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: String::new(),
            items: vec![],
            style: None,
            selected: 0,
        }
    }
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }
    pub fn style(mut self, style: OverlayStyle) -> Self {
        self.style = Some(style);
        self
    }
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }
    pub fn action(mut self, label: impl Into<String>, intent: Intent) -> Self {
        self.items.push(Entry::new(label, "", intent));
        self
    }
    pub fn command(mut self, label: impl Into<String>, id: impl Into<String>) -> Self {
        self.items.push(Entry {
            label: label.into(),
            hint: String::new(),
            checked: None,
            decision: Decision::Command(id.into()),
        });
        self
    }
    /// Add secondary text to the most recently added option.
    pub fn hint(mut self, text: impl Into<String>) -> Self {
        if let Some(entry) = self.items.last_mut() {
            entry.hint = text.into();
        }
        self
    }
}

/// An opening view with no mandatory delay. The last frame is the static poster
/// for reduced motion. A background operation may continue after dismissal.
#[derive(Debug, Clone)]
pub struct Splash {
    pub(crate) title: String,
    pub(crate) status: String,
    pub(crate) enter: String,
    pub(crate) art: Art,
    pub(crate) compact_art: Art,
    pub(crate) interval_ms: u32,
    pub(crate) tone: Tone,
    pub(crate) progress: Option<u8>,
    pub(crate) repeat: bool,
}
impl Splash {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            status: "正在加载…".into(),
            enter: "先进入".into(),
            art: Art { frames: &[] },
            compact_art: Art { frames: &[] },
            interval_ms: 120,
            tone: Tone::Accent,
            progress: None,
            repeat: false,
        }
    }
    pub fn art(mut self, art: Art) -> Self {
        self.art = art;
        self
    }
    /// Use this smaller set if the widest or tallest regular frame won't fit.
    pub fn compact_art(mut self, art: Art) -> Self {
        self.compact_art = art;
        self
    }
    pub fn status(mut self, status: impl Into<String>) -> Self {
        self.status = status.into();
        self
    }
    pub fn enter(mut self, label: impl Into<String>) -> Self {
        self.enter = label.into();
        self
    }
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
    pub fn interval(mut self, millis: u32) -> Self {
        self.interval_ms = millis.clamp(34, 60_000);
        self
    }
    pub fn repeat(mut self, repeat: bool) -> Self {
        self.repeat = repeat;
        self
    }
    /// Supply a measured percentage. Omit it for an indeterminate indicator.
    pub fn progress(mut self, percent: u8) -> Self {
        self.progress = Some(percent.min(100));
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dock {
    TopLeft,
    Top,
    #[default]
    TopRight,
    BottomLeft,
    Bottom,
    BottomRight,
}

/// One visual notification. Its text is also available through the ordinary
/// notice stream, including on a terminal with no animation and in linear mode.
#[derive(Clone, Debug)]
pub struct Toast {
    pub(crate) text: String,
    pub(crate) tone: Tone,
    pub(crate) mark: char,
    pub(crate) dock: Dock,
    pub(crate) duration: u32,
    pub(crate) key: Option<String>,
    pub(crate) width: u16,
}
impl Toast {
    pub fn new(text: impl Into<String>, tone: Tone, mark: char) -> Self {
        Self {
            text: text.into(),
            tone,
            mark,
            dock: Dock::TopRight,
            duration: 3000,
            key: None,
            width: 52,
        }
    }
    pub fn info(text: impl Into<String>) -> Self {
        Self::new(text, Tone::Accent, 'i')
    }
    pub fn success(text: impl Into<String>) -> Self {
        Self::new(text, Tone::Positive, '✓')
    }
    pub fn warning(text: impl Into<String>) -> Self {
        Self::new(text, Tone::Warning, '!')
    }
    pub fn error(text: impl Into<String>) -> Self {
        Self::new(text, Tone::Error, '×')
    }
    pub fn at(mut self, dock: Dock) -> Self {
        self.dock = dock;
        self
    }
    pub fn width(mut self, cols: u16) -> Self {
        self.width = cols.max(10);
        self
    }
    pub fn duration(mut self, millis: u32) -> Self {
        self.duration = millis.clamp(250, 86_400_000);
        self
    }
    /// Stay visible until explicitly cleared or replaced by another notice.
    pub fn persistent(mut self) -> Self {
        self.duration = 0;
        self
    }
    /// Repeated events sharing a key collapse into a count while visible.
    /// The key never crosses the host bridge.
    pub fn group(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
}
