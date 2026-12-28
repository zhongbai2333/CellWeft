//! Task-oriented starting points. A preset only assembles ordinary blocks
//! and sets page defaults. It has no renderer, state or focus rules of its own.
use super::{Block, PageError, PageLayout, Split, centered, fluid, split, stack, workspace};
use crate::{Session, Style, Toolbar};

/// Choose reading order once, then let each container reflow at its own width.
///
///     use cellweft_core::prelude::*;
///     let overview = Composition::monitor(
///         lead("2 items need review"),
///         Field::button("review", "Review"),
///     ).minimums(28, 24).after(note("Updated every hour"));
///     let screen = overview.build("inbox", "Inbox")?.with_layout(fluid());
///     # Ok::<(), PageError>(())
///
/// Use `.into_block()` inside a tab or another layout. Only `.build()`
/// applies the preset's page policy, spacing and compact toolbar.
#[derive(Debug, Clone)]
pub struct Composition<R = Block> {
    body: R,
    page: PageLayout,
    gap: [u16; 2],
}

impl Composition<Split> {
    /// The reading gets more space. Supporting controls follow on narrow screens.
    pub fn monitor(reading: impl Into<Block>, tools: impl Into<Block>) -> Self {
        Self {
            body: split(reading, tools).ratio(3, 2).minimums(40, 36),
            page: fluid(),
            gap: [4, 1],
        }
    }

    /// Editable content first, its result or reference material second.
    pub fn editor(controls: impl Into<Block>, result: impl Into<Block>) -> Self {
        Self {
            body: split(controls, result).ratio(3, 2).minimums(44, 32),
            page: fluid(),
            gap: [3, 1],
        }
    }

    /// A slim index followed by a larger detail pane. Supply the detail as
    /// a normal block so that it also remains readable without a selection.
    pub fn browse(index: impl Into<Block>, detail: impl Into<Block>) -> Self {
        Self {
            body: split(index, detail).ratio(1, 2).minimums(24, 40),
            page: fluid(),
            gap: [3, 1],
        }
    }

    pub fn ratio(mut self, first: u16, second: u16) -> Self {
        self.body = self.body.ratio(first, second);
        self
    }

    pub fn minimums(mut self, first: u16, second: u16) -> Self {
        self.body = self.body.minimums(first, second);
        self
    }
}

impl Composition {
    /// A short line between labels and values, even on a wide desktop.
    /// This cap is local to the form and can be replaced with `.with_layout`.
    pub fn form(fields: impl Into<Block>) -> Self {
        Self {
            body: fields.into(),
            page: centered(80),
            gap: [3, 1],
        }
    }

    /// Keep the working area first in the space budget. A live preview
    /// and section navigation join it as room permits. Attach a panel to
    /// the returned session to supply the preview, including on phones.
    pub fn workbench(main: impl Into<Block>) -> Self {
        Self {
            body: main.into(),
            page: workspace().into(),
            gap: [3, 0],
        }
    }

    /// Any application-defined layout, with compact page chrome.
    pub fn custom(body: impl Into<Block>) -> Self {
        Self {
            body: body.into(),
            page: fluid(),
            gap: [2, 0],
        }
    }
}

impl<R: Into<Block>> Composition<R> {
    /// Insert a full-width introduction in source, focus and reading order.
    pub fn before(self, intro: impl Into<Block>) -> Composition {
        self.map_body(|body| stack([intro.into(), body]))
    }

    /// Place supporting content after both panes, even when stacked.
    pub fn after(self, more: impl Into<Block>) -> Composition {
        self.map_body(|body| stack([body, more.into()]))
    }

    /// Wrap, decorate or combine the body without losing page defaults.
    pub fn map_body(self, map: impl FnOnce(Block) -> Block) -> Composition {
        Composition {
            body: map(self.body.into()),
            page: self.page,
            gap: self.gap,
        }
    }

    pub fn into_block(self) -> Block {
        self.body.into()
    }

    /// The returned session accepts all ordinary page, style and behavior overrides.
    pub fn build(self, id: &str, title: &str) -> Result<Session, PageError> {
        let [x, y] = self.gap;
        Ok(Session::page(id, title, self.body)?
            .with_layout(self.page)
            .style(Style::default().gap(x, y))
            .hierarchy(crate::Hierarchy::quiet())
            .toolbar(Toolbar::Compact))
    }
}
