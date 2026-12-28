use super::{Block, Part};
use crate::{Border, Tone};

/// Apply local padding and a character border around any block. On a narrow
/// viewport horizontal padding yields before the border, then the border
/// yields before any controls. A frame adds no focus stop.
#[derive(Debug, Clone)]
pub struct Frame {
    pub(super) child: Block,
    pub(super) border: Option<Border>,
    pub(super) padding: [u16; 2],
    pub(super) tone: Option<Tone>,
}

pub fn frame(child: impl Into<Block>) -> Frame {
    Frame {
        child: child.into(),
        border: None,
        padding: [1, 0],
        tone: None,
    }
}

impl Frame {
    pub fn border(mut self, border: Border) -> Self {
        self.border = Some(border);
        self
    }
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }
    pub fn padding(mut self, columns: u16, rows: u16) -> Self {
        self.padding = [columns, rows];
        self
    }
}

impl From<Frame> for Block {
    fn from(value: Frame) -> Self {
        Self(Part::Frame(Box::new(value)))
    }
}
