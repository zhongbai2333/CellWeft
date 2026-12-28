use super::{Block, Part};
use crate::Tone;
use serde::Serialize;
use unicode_width::UnicodeWidthStr;

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

/// A reusable treatment for text in ordinary terminal cells. Decoration
/// does not change the words read by assistive technologies or the transcript.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize)]
pub struct TextStyle {
    pub alignment: Align,
    pub tone: Tone,
    pub bold: bool,
    pub measure: Option<u16>,
    pub indent: u16,
    /// Mark the first line, hanging continuations below its text.
    pub marker: &'static str,
    /// Extend a short start-aligned line with the page's horizontal rule.
    pub rule: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            alignment: Align::Start,
            tone: Tone::Foreground,
            bold: false,
            measure: None,
            indent: 0,
            marker: "",
            rule: false,
        }
    }
}

impl TextStyle {
    pub fn lead() -> Self {
        Self {
            bold: true,
            marker: "|",
            ..Self::default()
        }
    }
    pub fn note() -> Self {
        Self {
            indent: 2,
            tone: Tone::Muted,
            ..Self::default()
        }
    }
    /// Default treatment for a section at this depth. The level affects
    /// ink only. Nest sections to set the depth in the accessible outline.
    pub fn heading(style: &crate::Style, level: u8) -> Self {
        if level <= 2 {
            Self {
                tone: style.heading,
                marker: style.symbols.section,
                bold: true,
                rule: true,
                ..Self::default()
            }
        } else {
            Self {
                tone: style.heading,
                bold: true,
                indent: u16::from(level - 2) * 2,
                marker: if style.symbols.section.is_empty() {
                    ""
                } else {
                    "::"
                },
                ..Self::default()
            }
        }
    }

    /// Preserve room for the text before allocating cells to decoration.
    /// Markers are all-or-nothing. Never turn a wide glyph into half a cell.
    pub(crate) fn column(self, available: u16) -> (u16, u16, u16) {
        let measure = self.measure.unwrap_or(available).max(2).min(available);
        let room = measure.saturating_sub(8);
        let indent = self.indent.min(room);
        let marker = self.marker.width();
        let prefix = if marker > 0
            && marker < usize::from(room - indent)
            && !self.marker.contains(char::is_control)
        {
            marker as u16 + 1
        } else {
            0
        };
        (
            (available - measure) / 2 + indent,
            prefix,
            measure - indent - prefix,
        )
    }
}

/// A paragraph wraps on graphemes and exposes its original content. Empty
/// text is a blank line. The same type works in pages and live panels.
#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
pub struct Paragraph {
    pub(crate) text: String,
    #[serde(flatten)]
    pub(crate) style: TextStyle,
}

pub fn paragraph(text: impl Into<String>) -> Paragraph {
    Paragraph {
        text: text
            .into()
            .replace(|c: char| c != '\n' && c.is_control(), " "),
        style: TextStyle::default(),
    }
}

/// Emphasize one reading or conclusion without creating a heading or a button.
pub fn lead(text: impl Into<String>) -> Paragraph {
    paragraph(text).style(TextStyle::lead())
}

/// Indent an explanation so that it stays subordinate even in monochrome.
pub fn note(text: impl Into<String>) -> Paragraph {
    paragraph(text).style(TextStyle::note())
}

impl Paragraph {
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }
    pub fn align(mut self, alignment: Align) -> Self {
        self.style.alignment = alignment;
        self
    }
    pub fn tone(mut self, tone: Tone) -> Self {
        self.style.tone = tone;
        self
    }
    pub fn bold(mut self) -> Self {
        self.style.bold = true;
        self
    }
    pub fn marker(mut self, marker: &'static str) -> Self {
        self.style.marker = marker;
        self
    }
    /// Continue the last line with the page rule when it is start-aligned.
    pub fn rule(mut self, show: bool) -> Self {
        self.style.rule = show;
        self
    }
    pub fn indent(mut self, cells: u16) -> Self {
        self.style.indent = cells;
        self
    }
    /// Center a readable text column inside the space assigned by the parent.
    pub fn measure(mut self, columns: u16) -> Self {
        self.style.measure = Some(columns.max(2));
        self
    }
    /// Use the same wrapping as painting, including hanging indentation.
    pub fn height(&self, available: u16) -> usize {
        let (_, _, width) = self.style.column(available);
        crate::grid::wrap(self.text(), width.into()).len()
    }
}

impl From<Paragraph> for Block {
    fn from(value: Paragraph) -> Self {
        Self(Part::Paragraph(value))
    }
}

/// A read-only paragraph computed from the current session. Keep the
/// callback pure as both measurement and accessibility need the result.
#[cfg(feature = "components")]
pub fn live_text(render: impl Fn(&crate::Session) -> Paragraph + 'static) -> Block {
    use crate::component::{Context, Painter, State, Widget, widget};
    use crate::{Field, Session};
    struct Live<F>(F);
    impl<F: Fn(&Session) -> Paragraph + 'static> Widget for Live<F> {
        fn measure(&self, ctx: &Context<'_>) -> usize {
            (self.0)(ctx.session).height(ctx.width)
        }
        fn draw(&self, ctx: &Context<'_>, painter: &mut Painter<'_>) {
            painter.paragraph(&(self.0)(ctx.session));
        }
        fn describe(&self, s: &Session, _: Option<&Field>, _: &State) -> String {
            (self.0)(s).text
        }
    }
    widget(Live(render))
}
