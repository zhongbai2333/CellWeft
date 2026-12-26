//! Flatten the layout into a row plan. Scroll and hit testing use physical
//! rows. Keyboard traversal always follows the original field order.
use cellweft_core::{Layout, layout::tracks};

pub(crate) enum Content<'a> {
    Heading(&'a str),
    Field(usize),
}

pub(crate) struct Placement<'a> {
    pub row: usize,
    pub left: u16,
    pub width: u16,
    pub content: Content<'a>,
}

#[derive(Default)]
pub(crate) struct Plan<'a> {
    pub lines: Vec<Placement<'a>>,
    pub height: usize,
    pub stride: usize,
}

impl<'a> Plan<'a> {
    pub fn new(layout: &'a Layout, width: u16, height: u16, touch: bool) -> Self {
        let mut plan = Self {
            stride: 1,
            ..Self::default()
        };
        plan.height = plan.place(layout, 0, width, 0);
        if touch && height >= 6 || plan.height * 2 <= height as usize {
            plan.lines.clear();
            plan.stride = 2;
            plan.height = plan.place(layout, 0, width, 0);
        }
        plan
    }
    pub fn focus(&self, index: Option<usize>) -> usize {
        self.lines
            .iter()
            .find_map(|entry| match entry.content {
                Content::Field(i) if Some(i) == index => Some(entry.row),
                _ => None,
            })
            .unwrap_or(0)
    }
    fn place(&mut self, layout: &'a Layout, left: u16, width: u16, mut row: usize) -> usize {
        match layout {
            Layout::Field { index } => {
                self.lines.push(Placement {
                    row,
                    left,
                    width,
                    content: Content::Field(*index),
                });
                row + self.stride
            }
            Layout::Grid {
                columns,
                min_width,
                children,
            } => {
                let count = tracks(width.into(), 2, (*min_width).into(), *columns);
                let stride = (usize::from(width) + 2) / count;
                let cell = (stride - 2) as u16;
                for group in children.chunks(count) {
                    let mut next = row;
                    for (i, child) in group.iter().enumerate() {
                        let x = left + (i * stride) as u16;
                        next = next.max(self.place(child, x, cell, row));
                    }
                    row = next;
                }
                row
            }
            Layout::Section { children, .. } | Layout::Stack { children } => {
                if let Layout::Section { title, .. } = layout {
                    self.lines.push(Placement {
                        row,
                        left,
                        width,
                        content: Content::Heading(title),
                    });
                    row += 1;
                }
                for child in children {
                    row = self.place(child, left, width, row);
                }
                row
            }
        }
    }
}
