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
mod composition;
mod frame;
#[cfg(feature = "components")]
mod interaction;
#[cfg(feature = "components")]
pub use interaction::*;
mod page;
mod paragraph;
mod section;
#[cfg(feature = "motion")]
mod transition;
pub use composition::*;
pub use frame::*;
pub use page::*;
pub use paragraph::*;
pub use section::*;
#[cfg(feature = "motion")]
pub use transition::*;

/// A reusable block is a plain Rust value. A component can be any function
/// returning a Block. Fields are consumed once when the page is compiled.
#[derive(Debug, Clone)]
pub struct Block(Part);

#[derive(Debug, Clone)]
enum Part {
    #[cfg(feature = "components")]
    Show(Condition, Box<Block>),
    #[cfg(feature = "components")]
    LiveLabel(Field, Label),
    #[cfg(feature = "components")]
    Command(Field, crate::Intent),
    #[cfg(feature = "motion")]
    Transition(Box<Transition>),
    #[cfg(feature = "components")]
    When(String, crate::Value, Box<Block>),
    #[cfg(feature = "components")]
    Widget(crate::component::Spec),
    Frame(Box<Frame>),
    Paragraph(Paragraph),
    Field(Field),
    Split(Box<Split>),
    Stack(Vec<Block>, Option<u16>),
    Section(Section),
    Grid {
        columns: usize,
        min_width: u16,
        children: Vec<Block>,
    },
}

/// Place content only while a previously declared field has this value.
/// Hidden fields retain their drafts and leave the focus order, palette and transcript.
#[cfg(feature = "components")]
pub fn when(id: &str, value: crate::Value, content: impl Into<Block>) -> Block {
    Block(Part::When(id.into(), value, Box::new(content.into())))
}
impl From<Field> for Block {
    fn from(value: Field) -> Self {
        Block(Part::Field(value))
    }
}

#[cfg(feature = "components")]
pub(crate) fn mount(spec: crate::component::Spec) -> Block {
    Block(Part::Widget(spec))
}

fn blocks(items: impl IntoIterator<Item = impl Into<Block>>) -> Vec<Block> {
    items.into_iter().map(Into::into).collect()
}

/// Stack in declaration order. Use Field::into() to mix a field with blocks.
pub fn stack(items: impl IntoIterator<Item = impl Into<Block>>) -> Block {
    Block(Part::Stack(blocks(items), None))
}

/// Use local spacing between related items. In particular, flow(0, ...)
/// keeps a reading and its note together on a generously spaced page.
pub fn flow(rows: u16, items: impl IntoIterator<Item = impl Into<Block>>) -> Block {
    Block(Part::Stack(blocks(items), Some(rows)))
}

/// A heading supplies the default group to its descendants.
pub fn section(
    title: impl Into<String>,
    items: impl IntoIterator<Item = impl Into<Block>>,
) -> Block {
    Section::new(title, items).into()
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

/// Auto-fit as many equal tracks as the current container can hold.
pub fn dashboard(min_width: u16, items: impl IntoIterator<Item = impl Into<Block>>) -> Block {
    grid(usize::MAX, min_width, items)
}

/// Two panes with independent minimums. Below their combined width and
/// gutter the second pane follows the first in ordinary document order.
#[derive(Debug, Clone)]
pub struct Split {
    #[cfg(feature = "widgets")]
    ratio_key: Option<String>,
    left: Block,
    right: Block,
    weights: [u16; 2],
    minima: [u16; 2],
}

pub fn split(left: impl Into<Block>, right: impl Into<Block>) -> Split {
    Split {
        #[cfg(feature = "widgets")]
        ratio_key: None,
        left: left.into(),
        right: right.into(),
        weights: [1, 1],
        minima: [34, 34],
    }
}

impl Split {
    /// Bind the leading pane's percentage to a slider or stepper declared above it.
    #[cfg(feature = "widgets")]
    pub fn ratio_from(mut self, id: &str) -> Self {
        self.ratio_key = Some(id.into());
        self
    }
    pub fn ratio(mut self, left: u16, right: u16) -> Self {
        self.weights = [left, right];
        self
    }
    pub fn minimums(mut self, left: u16, right: u16) -> Self {
        self.minima = [left, right];
        self
    }
}

impl From<Split> for Block {
    fn from(value: Split) -> Self {
        Self(Part::Split(Box::new(value)))
    }
}

/// Structural nodes refer to indices in the same immutable form snapshot.
/// A width change never rebuilds the form, values, or keyboard navigation.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Layout {
    #[cfg(feature = "components")]
    Show {
        index: usize,
        child: Box<Layout>,
    },
    #[cfg(feature = "motion")]
    Transition {
        index: usize,
        effects: Effects,
        child: Box<Layout>,
    },
    #[cfg(feature = "components")]
    When {
        driver: usize,
        value: crate::Value,
        child: Box<Layout>,
    },
    /// A mounted extension. The executable is held by Session and never serialized.
    #[cfg(feature = "components")]
    Widget {
        index: usize,
        binding: Option<usize>,
        preferred: u16,
    },
    Frame {
        border: Option<crate::Border>,
        padding: [u16; 2],
        tone: Option<crate::Tone>,
        child: Box<Layout>,
    },
    Paragraph {
        index: usize,
        paragraph: Paragraph,
    },
    Split {
        #[cfg(feature = "widgets")]
        #[serde(skip_serializing_if = "Option::is_none")]
        ratio_key: Option<String>,
        weights: [u16; 2],
        minima: [u16; 2],
        children: Box<[Layout; 2]>,
    },
    Field {
        index: usize,
    },
    Stack {
        #[serde(skip_serializing_if = "Option::is_none")]
        gap: Option<u16>,
        children: Vec<Layout>,
    },
    Section {
        index: usize,
        level: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        style: Option<TextStyle>,
        #[serde(skip_serializing_if = "Option::is_none")]
        gap: Option<u16>,
        title: String,
        children: Vec<Layout>,
    },
    Grid {
        columns: usize,
        min_width: u16,
        children: Vec<Layout>,
    },
}

impl Layout {
    #[cfg(not(feature = "components"))]
    pub fn visible(&self, _: &crate::Form) -> bool {
        true
    }
    #[cfg(feature = "components")]
    pub fn visible(&self, form: &crate::Form) -> bool {
        if let Self::Show { index, child } = self {
            return form.gate(*index) && child.visible(form);
        }
        if let Self::When {
            driver,
            value,
            child,
        } = self
        {
            return form
                .fields()
                .get(*driver)
                .is_some_and(|f| form.visible(&f.id) && f.control.value().as_ref() == Some(value))
                && child.visible(form);
        }
        // Conditional descendants can empty a whole section or column.
        // Remove its heading, frame and gutter together, keeping IDs stable.
        let children = self.children();
        children.is_empty() || children.iter().any(|child| child.visible(form))
    }
    pub fn visit_visible(&self, form: &crate::Form, visitor: &mut impl FnMut(&Layout)) {
        if self.visible(form) {
            visitor(self);
            for child in self.children() {
                child.visit_visible(form, visitor);
            }
        }
    }
    /// Structural reading order, independent of the current wrap points.
    pub fn children(&self) -> &[Layout] {
        match self {
            #[cfg(feature = "components")]
            Self::Widget { .. } => &[],
            #[cfg(feature = "components")]
            Self::When { child, .. } | Self::Show { child, .. } => std::slice::from_ref(child),
            Self::Section { children, .. }
            | Self::Stack { children, .. }
            | Self::Grid { children, .. } => children,
            Self::Split { children, .. } => children.as_slice(),
            #[cfg(feature = "motion")]
            Self::Transition { child, .. } => std::slice::from_ref(child),
            Self::Frame { child, .. } => std::slice::from_ref(child),
            Self::Field { .. } | Self::Paragraph { .. } => &[],
        }
    }

    pub fn visit(&self, visitor: &mut impl FnMut(&Layout)) {
        visitor(self);
        for child in self.children() {
            child.visit(visitor);
        }
    }

    /// A split keeps both of its configured minima. A wrapping grid aims
    /// for two tracks, allowing further tracks to flow as space permits.
    /// This is a hint to workspace, never a constraint on a narrow window.
    pub fn preferred_width(&self, style: &crate::Style) -> u16 {
        let gap = style.column_gap;
        match self {
            #[cfg(feature = "motion")]
            Self::Transition { child, .. } => child.preferred_width(style),
            #[cfg(feature = "components")]
            Self::Widget { preferred, .. } => *preferred,
            #[cfg(feature = "components")]
            Self::When { child, .. } | Self::Show { child, .. } => child.preferred_width(style),
            Self::Field { .. } | Self::Paragraph { .. } => 0,
            Self::Section { children, .. } | Self::Stack { children, .. } => children
                .iter()
                .map(|child| child.preferred_width(style))
                .max()
                .unwrap_or(0),
            Self::Split { minima, .. } => minima[0].saturating_add(minima[1]).saturating_add(gap),
            Self::Grid {
                columns, min_width, ..
            } if *columns > 1 => min_width.saturating_mul(2).saturating_add(gap),
            Self::Grid { min_width, .. } => *min_width,
            Self::Frame {
                border,
                padding,
                child,
                ..
            } => {
                let edge = u16::from(border.unwrap_or(style.border) != crate::Border::None);
                child
                    .preferred_width(style)
                    .saturating_add(padding[0].saturating_add(edge).saturating_mul(2))
            }
        }
    }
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
    #[cfg(feature = "motion")]
    transitions: usize,
    #[cfg(feature = "components")]
    components: crate::component::Registry,
    paragraphs: usize,
    sections: usize,
    section_depth: u8,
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
        let children = |compiler: &mut Self,
                        items: Vec<Block>,
                        group: &str,
                        path: &str|
         -> Result<Vec<Layout>, PageError> {
            if items.is_empty() {
                return Err(PageError {
                    path: format!("{path} / 空容器"),
                    reason: Reject::InvalidField,
                });
            }
            items
                .into_iter()
                .enumerate()
                .map(|(i, b)| compiler.compile(b, group, &format!("{path} / {}", i + 1), depth + 1))
                .collect()
        };
        Ok(match block.0 {
            #[cfg(feature = "components")]
            Part::Command(mut field, intent) => {
                if !matches!(field.control, crate::Control::Button) {
                    return Err(invalid(&field.id));
                }
                field
                    .presentation
                    .get_or_insert(crate::Presentation::Command);
                self.components.commands.insert(field.id.clone(), intent);
                self.compile(field.into(), section, path, depth)?
            }
            #[cfg(feature = "components")]
            Part::LiveLabel(field, label) => {
                self.components.labels.push((self.fields.len(), label.0));
                self.compile(field.into(), section, path, depth)?
            }
            #[cfg(feature = "components")]
            Part::Show(test, content) => {
                let index = self.components.gates.len();
                let start = self.fields.len();
                self.components.gates.push((start..start, test.0));
                let child = Box::new(self.compile(*content, section, path, depth + 1)?);
                self.components.gates[index].0.end = self.fields.len();
                Layout::Show { index, child }
            }
            #[cfg(feature = "motion")]
            Part::Transition(t) => {
                let index = self.transitions;
                self.transitions += 1;
                let Transition { effects, child } = *t;
                let child = Box::new(self.compile(child, section, path, depth + 1)?);
                if let Some(id) = &effects.watch
                    && !self
                        .fields
                        .iter()
                        .any(|f| f.id == *id && !matches!(f.control, crate::Control::Button))
                {
                    return Err(invalid(&format!("动效引用未知字段 {id}")));
                }
                Layout::Transition {
                    index,
                    effects,
                    child,
                }
            }
            #[cfg(feature = "components")]
            Part::When(id, value, content) => {
                let driver = self
                    .fields
                    .iter()
                    .position(|f| f.id == id)
                    .ok_or_else(|| invalid(&format!("条件引用未声明的字段 {id}")))?;
                self.fields[driver]
                    .control
                    .validate_value(&value)
                    .map_err(|_| invalid(&format!("条件值无效 {id}")))?;
                let index = self.components.conditions.len();
                let start = self.fields.len();
                self.components
                    .conditions
                    .push((driver, value.clone(), start..start));
                let child = Box::new(self.compile(*content, section, path, depth + 1)?);
                self.components.conditions[index].2.end = self.fields.len();
                Layout::When {
                    driver,
                    value,
                    child,
                }
            }
            #[cfg(feature = "components")]
            Part::Widget(spec) => {
                spec.widget.validate().map_err(|reason| PageError {
                    path: format!("{path} / 组件"),
                    reason,
                })?;
                let binding = if let Some(field) = spec.binding {
                    let i = self.fields.len();
                    self.compile((*field).into(), section, path, depth)?;
                    Some(i)
                } else {
                    None
                };
                let preferred = spec.widget.preferred_width();
                let index = self.components.push(spec.widget, binding);
                Layout::Widget {
                    index,
                    binding,
                    preferred,
                }
            }
            Part::Frame(frame) => Layout::Frame {
                border: frame.border,
                padding: frame.padding,
                tone: frame.tone,
                child: Box::new(self.compile(frame.child, section, path, depth + 1)?),
            },
            Part::Paragraph(paragraph) => {
                let index = self.paragraphs;
                self.paragraphs += 1;
                Layout::Paragraph { index, paragraph }
            }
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
            Part::Stack(items, gap) => Layout::Stack {
                gap,
                children: children(self, items, section, path)?,
            },
            Part::Split(pair) => {
                let Split {
                    #[cfg(feature = "widgets")]
                    ratio_key,
                    left,
                    right,
                    weights,
                    minima,
                } = *pair;
                if weights.contains(&0) || minima.iter().any(|&w| w < 12) {
                    return Err(invalid("分栏权重须为正数，最小宽度至少 12 格"));
                }
                #[cfg(feature="widgets")]
                if let Some(id)=&ratio_key && !self.fields.iter().any(|f|&f.id==id && matches!(f.control,crate::Control::Stepper{min,max,..} if min>=0 && max<=100)){
                    return Err(invalid("分栏比例须绑定已声明的 0 到 100 数值控件"))
                }
                Layout::Split {
                    #[cfg(feature = "widgets")]
                    ratio_key,
                    weights,
                    minima,
                    children: Box::new([
                        self.compile(left, section, &format!("{path} / 1"), depth + 1)?,
                        self.compile(right, section, &format!("{path} / 2"), depth + 1)?,
                    ]),
                }
            }
            Part::Section(Section {
                title,
                page_title,
                items,
                style,
                gap,
            }) => {
                if title.trim().is_empty() || title.contains(char::is_control) {
                    return Err(invalid("分组标题"));
                }
                let index = self.sections;
                self.sections += 1;
                let parent = self.section_depth;
                self.section_depth = if page_title { 0 } else { parent + 1 };
                let level = (self.section_depth + 1).min(6);
                let children = children(self, items, &title, &format!("{path} / {title}"))?;
                self.section_depth = parent;
                Layout::Section {
                    index,
                    level,
                    title,
                    style,
                    gap,
                    children,
                }
            }
            Part::Grid {
                columns,
                min_width,
                children: items,
            } => {
                if columns == 0 || min_width < 12 {
                    return Err(invalid("至少一列，最小列宽至少 12 格"));
                }
                Layout::Grid {
                    columns: columns.min(items.len()),
                    min_width,
                    children: children(self, items, section, path)?,
                }
            }
        })
    }
}

impl Session {
    /// A component's alternate description for a transcript or assistive device.
    pub fn description(&self, layout: &Layout) -> Option<(Option<usize>, String)> {
        #[cfg(feature = "components")]
        if let Layout::Widget { index, binding, .. } = layout {
            let mounted = self.components.items.get(*index)?;
            return Some((*binding, mounted.description(self)));
        }
        let _ = layout;
        None
    }
    /// Return the widget-specific description of a field, if present.
    pub fn description_of(&self, id: &str) -> Option<String> {
        #[cfg(feature = "components")]
        if let Some((i, _)) = self.components.binding(id, self.form()) {
            return Some(self.components.items[i].description(self));
        }
        let _ = id;
        None
    }
    /// Build a page with a stable flat form and a separate visual hierarchy.
    pub fn page(id: &str, title: &str, root: impl Into<Block>) -> Result<Self, PageError> {
        let mut compiler = Compiler::default();
        let layout = compiler.compile(root.into(), "", title, 0)?;
        #[cfg(feature = "components")]
        compiler.check_commands(&HashSet::new())?;
        let mut ui = Session::new(id, title, compiler.fields).map_err(|reason| PageError {
            path: format!("{title} [{id}]"),
            reason,
        })?;
        #[cfg(feature = "components")]
        {
            ui.components = compiler.components;
        }
        ui.layout = Some(layout);
        #[cfg(feature = "components")]
        ui.refresh_visibility();
        Ok(ui)
    }
    pub fn layout(&self) -> Option<&Layout> {
        #[cfg(feature = "components")]
        if let Some(page) = self.navigation.active() {
            return Some(&page.layout);
        }
        self.layout.as_ref()
    }
}

/// Compose mixed fields, containers and third-party builders in one array.
/// Every item is evaluated once and uses its normal conversion to Block.
///
///     use cellweft_core::prelude::*;
///     let page = stack(blocks![
///         paragraph("编辑偏好").bold(),
///         Field::switch("wrap","自动换行",true),
///         frame(paragraph("预览")),
///     ]);
///     # let _ = page;
#[macro_export]
macro_rules! blocks {
    () => { [] as [$crate::Block; 0] };
    ($($item:expr),+ $(,)?) => {
        [$(::core::convert::Into::<$crate::Block>::into($item)),+]
    };
}
