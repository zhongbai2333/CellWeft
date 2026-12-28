use super::{Block, Part, TextStyle, blocks};

/// A named group in the page outline. Nesting determines semantic depth,
/// independent of its visual treatment or the current number of columns.
#[derive(Debug, Clone)]
pub struct Section {
    pub(super) title: String,
    pub(super) items: Vec<Block>,
    pub(super) style: Option<TextStyle>,
    pub(super) gap: Option<u16>,
    pub(super) page_title: bool,
}

impl Section {
    pub fn new(
        title: impl Into<String>,
        items: impl IntoIterator<Item = impl Into<Block>>,
    ) -> Self {
        Self {
            title: title.into(),
            items: blocks(items),
            style: None,
            gap: None,
            page_title: false,
        }
    }

    /// Use this group as the page's own level-one heading. Pair it with
    /// hidden header chrome. Descendants start at level two as usual.
    pub fn as_title(mut self) -> Self {
        self.page_title = true;
        self
    }

    /// Override this heading only. Child headings retain their own styles.
    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Space between direct children, without detaching the title from the first.
    pub fn gap(mut self, rows: u16) -> Self {
        self.gap = Some(rows);
        self
    }
}

impl From<Section> for Block {
    fn from(value: Section) -> Self {
        Self(Part::Section(value))
    }
}

/// Roles shared by the entire page. Local `Section::style` takes precedence.
/// Leaving a heading unset inherits the resolved page style and its symbols.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, serde::Serialize)]
pub struct Hierarchy {
    pub title: crate::Tone,
    /// When absent, global commands use the ordinary action tone.
    pub commands: Option<crate::Tone>,
    /// Direct children of the page title (level two).
    pub section: Option<TextStyle>,
    /// Deeper headings. Their semantic levels remain distinct.
    pub subsection: Option<TextStyle>,
}

impl Hierarchy {
    /// Keep global commands legible while reserving accent for the task.
    pub fn quiet() -> Self {
        Self {
            commands: Some(crate::Tone::Foreground),
            ..Self::default()
        }
    }

    pub(crate) fn at(&self, style: &crate::Style, level: u8) -> TextStyle {
        if level == 1 {
            return TextStyle {
                tone: self.title,
                bold: true,
                ..TextStyle::default()
            };
        }
        let selected = if level == 2 {
            self.section
        } else {
            self.subsection
        };
        selected.unwrap_or_else(|| TextStyle::heading(style, level))
    }
}

impl crate::Session {
    pub fn hierarchy(mut self, hierarchy: Hierarchy) -> Self {
        self.hierarchy = hierarchy;
        self.layout_changed();
        self
    }
}
