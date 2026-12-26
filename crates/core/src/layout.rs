//! Compose ordinary fields into responsive pages without importing a renderer.
//!
//!     use cellweft_core::{Field, Session, layout::*};
//!     let page = Session::page("book", "阅读", columns([
//!         section("段落", [Field::stepper("indent", "首行缩进", 2, 0, 4, "em")]),
//!         section("标题", [Field::switch("bold", "加粗", true)]),
//!     ]))?;
//!     assert_eq!(page.form().current().unwrap().group, "段落");
//!     # Ok::<(), PageError>(())
//!
use crate::{Field, Reject, Session};
use serde::Serialize;
use std::{collections::HashSet, fmt};

/// A reusable block is a plain Rust value. A component can be any function
/// returning a Block. Fields are consumed once when the page is compiled.
#[derive(Debug, Clone)]
pub struct Block(Part);

#[derive(Debug, Clone)]
enum Part {
    Field(Field),
    Stack(Vec<Block>),
    Section(String, Vec<Block>),
    Grid {
        columns: usize,
        min_width: u16,
        children: Vec<Block>,
    },
}

impl From<Field> for Block {
    fn from(value: Field) -> Self {
        Block(Part::Field(value))
    }
}

fn blocks(items: impl IntoIterator<Item = impl Into<Block>>) -> Vec<Block> {
    items.into_iter().map(Into::into).collect()
}

/// Stack in declaration order. Use Field::into() to mix a field with blocks.
pub fn stack(items: impl IntoIterator<Item = impl Into<Block>>) -> Block {
    Block(Part::Stack(blocks(items)))
}

/// A heading supplies the default group to its descendants.
pub fn section(
    title: impl Into<String>,
    items: impl IntoIterator<Item = impl Into<Block>>,
) -> Block {
    Block(Part::Section(title.into(), blocks(items)))
}

/// Equal-width columns, wrapping at 34 character cells per column.
pub fn columns(items: impl IntoIterator<Item = impl Into<Block>>) -> Block {
    let children = blocks(items);
    Block(Part::Grid {
        columns: children.len(),
        min_width: 34,
        children,
    })
}

/// At most 'columns' tracks, with at least 'min_width' logical cells each
/// when side-by-side. A single track always fits the available width.
pub fn grid(
    columns: usize,
    min_width: u16,
    items: impl IntoIterator<Item = impl Into<Block>>,
) -> Block {
    Block(Part::Grid {
        columns,
        min_width,
        children: blocks(items),
    })
}

/// Structural nodes refer to indices in the same immutable form snapshot.
/// A width change never rebuilds the form, values, or keyboard navigation.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Layout {
    Field {
        index: usize,
    },
    Stack {
        children: Vec<Layout>,
    },
    Section {
        title: String,
        children: Vec<Layout>,
    },
    Grid {
        columns: usize,
        min_width: u16,
        children: Vec<Layout>,
    },
}

/// Shared wrapping rule. The host converts cells to pixels, points or dp.
pub fn tracks(width: usize, gap: usize, minimum: usize, max: usize) -> usize {
    let count = width.saturating_add(gap) / minimum.saturating_add(gap).max(1);
    count.clamp(1, max.max(1))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageError {
    pub path: String,
    pub reason: Reject,
}
impl fmt::Display for PageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} · {}", self.path, self.reason)
    }
}
impl std::error::Error for PageError {}

#[derive(Default)]
struct Compiler {
    fields: Vec<Field>,
    ids: HashSet<String>,
}

impl Compiler {
    fn compile(
        &mut self,
        block: Block,
        section: &str,
        path: &str,
        depth: usize,
    ) -> Result<Layout, PageError> {
        let invalid = |label: &str| PageError {
            path: format!("{path} / {label}"),
            reason: Reject::InvalidField,
        };
        if depth > 24 {
            return Err(invalid("布局嵌套超过 24 层"));
        }
        let mut children =
            |items: Vec<Block>, group: &str, path: &str| -> Result<Vec<Layout>, PageError> {
                if items.is_empty() {
                    return Err(PageError {
                        path: format!("{path} / 空容器"),
                        reason: Reject::InvalidField,
                    });
                }
                items
                    .into_iter()
                    .enumerate()
                    .map(|(i, b)| self.compile(b, group, &format!("{path} / {}", i + 1), depth + 1))
                    .collect()
            };
        Ok(match block.0 {
            Part::Field(mut field) => {
                if field.group.is_empty() {
                    field.group = section.into()
                }
                let error = |reason| PageError {
                    path: format!("{path} / {} [{}]", field.label, field.id),
                    reason,
                };
                field.validate().map_err(error)?;
                if !self.ids.insert(field.id.clone()) {
                    return Err(error(Reject::DuplicateId));
                }
                let index = self.fields.len();
                self.fields.push(field);
                Layout::Field { index }
            }
            Part::Stack(items) => Layout::Stack {
                children: children(items, section, path)?,
            },
            Part::Section(title, items) => {
                if title.trim().is_empty() || title.contains(char::is_control) {
                    return Err(invalid("分组标题"));
                }
                Layout::Section {
                    children: children(items, &title, &format!("{path} / {title}"))?,
                    title,
                }
            }
            Part::Grid {
                columns,
                min_width,
                children: items,
            } => {
                if columns == 0 || min_width < 22 {
                    return Err(invalid("至少一列，最小列宽至少 22 格"));
                }
                Layout::Grid {
                    columns: columns.min(items.len()),
                    min_width,
                    children: children(items, section, path)?,
                }
            }
        })
    }
}

impl Session {
    /// Build a page with a stable flat form and a separate visual hierarchy.
    pub fn page(id: &str, title: &str, root: impl Into<Block>) -> Result<Self, PageError> {
        let mut compiler = Compiler::default();
        let layout = compiler.compile(root.into(), "", title, 0)?;
        let mut ui = Session::new(id, title, compiler.fields).map_err(|reason| PageError {
            path: format!("{title} [{id}]"),
            reason,
        })?;
        ui.layout = Some(layout);
        Ok(ui)
    }
    pub fn layout(&self) -> Option<&Layout> {
        self.layout.as_ref()
    }
}
