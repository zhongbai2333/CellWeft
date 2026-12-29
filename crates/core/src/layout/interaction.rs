//! Compiled pages share one form and document. Routes own a disjoint range
//! of the form and remember focus by ID, never by presentation coordinates.
use super::{Block, Compiler, Layout, PageError, Part, stack, when};
use crate::{Chrome, Field, Intent, PageLayout, Presentation, Reject, Session, Value};
use std::{collections::HashSet, fmt, ops::Range, rc::Rc};

/// One route in a Session. Field IDs are application-wide so validation,
/// storage and history can locate a value without a separate path syntax.
pub struct Page {
    id: String,
    title: String,
    root: Block,
    initial: Option<String>,
    returning: Option<String>,
    chrome: Option<Chrome>,
    layout: Option<PageLayout>,
}
impl Page {
    pub fn new(id: &str, title: &str, root: impl Into<Block>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            root: root.into(),
            initial: None,
            returning: None,
            chrome: None,
            layout: None,
        }
    }
    /// Preferred focus on first visit. A hidden target falls back to the
    /// first enabled visible field. Later visits restore the user's position.
    pub fn focus(mut self, id: &str) -> Self {
        self.initial = Some(id.into());
        self
    }
    /// Override the remembered focus when returning to this page. Useful
    /// for a search field that submits through a separate Find button.
    pub fn return_focus(mut self, id: &str) -> Self {
        self.returning = Some(id.into());
        self
    }
    pub fn chrome(mut self, chrome: Chrome) -> Self {
        self.chrome = Some(chrome);
        self
    }
    pub fn layout(mut self, layout: impl Into<PageLayout>) -> Self {
        self.layout = Some(layout.into());
        self
    }
}

pub(crate) struct MountedPage {
    pub id: String,
    pub title: String,
    pub layout: Layout,
    pub fields: Range<usize>,
    pub gates: Range<usize>,
    pub initial: Option<String>,
    pub focus: Option<String>,
    pub returning: Option<String>,
    pub chrome: Option<Chrome>,
    pub placement: Option<PageLayout>,
}

#[derive(Clone)]
pub(super) struct Condition(pub Rc<dyn Fn(&Session) -> bool>);
#[derive(Clone)]
pub(super) struct Label(pub Rc<dyn Fn(&Session) -> String>);
impl fmt::Debug for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("condition")
    }
}
impl fmt::Debug for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("dynamic label")
    }
}

/// A pure visibility rule over confirmed data. Evaluated at interaction
/// boundaries and refresh_view(), never on every animation frame. Do not
/// derive it from focus, visibility or other derived labels.
pub fn show_if(test: impl Fn(&Session) -> bool + 'static, content: impl Into<Block>) -> Block {
    Block(Part::Show(
        Condition(Rc::new(test)),
        Box::new(content.into()),
    ))
}

/// An inline, initially closed group. It never writes an application value.
pub fn disclosure(id: &str, label: &str, content: impl Into<Block>) -> Block {
    let mut toggle = Field::switch(id, label, false).transient();
    toggle.presentation = Some(Presentation::Disclosure);
    stack([Block::from(toggle), when(id, Value::Flag(true), content)])
}

/// A full-row button whose accessible name and painted label stay together.
/// The label is centered by default. For a scan-friendly list, use
/// `button("book", "红楼梦").button_align(Align::Start).compact_height()`.
pub fn button(id: &str, label: &str) -> Field {
    let mut field = Field::button(id, label);
    field.presentation = Some(Presentation::Command);
    field
}

/// A single-line entry whose label doubles as its placeholder. A narrow
/// viewport can wrap the hint without moving the controls after submission.
/// The accessible name remains present while editing and after submission.
pub fn prompt(id: &str, label: &str, value: &str, limit: usize) -> Field {
    let mut field = Field::text(id, label, value, limit);
    field.presentation = Some(Presentation::Prompt);
    field
}

/// Emphasize the main action independently of keyboard focus. The field's
/// own tone overrides the default accent.
pub fn primary(id: &str, label: &str) -> Field {
    let mut field = button(id, label);
    field.presentation = Some(Presentation::Primary);
    field
}
pub fn live_primary(id: &str, label: impl Fn(&Session) -> String + 'static) -> Block {
    live_label(primary(id, id), label)
}
/// Keep field-specific help, style and accessible group when only the label
/// changes. The field ID and value semantics never change.
pub fn live_label(field: Field, label: impl Fn(&Session) -> String + 'static) -> Block {
    Block(Part::LiveLabel(field, Label(Rc::new(label))))
}

/// Recompute a button's label without remounting its state or changing focus.
pub fn live_button(id: &str, label: impl Fn(&Session) -> String + 'static) -> Block {
    live_label(button(id, id), label)
}

/// Bind a button to a framework operation without a callback. Navigation
/// destinations are checked while compiling the application.
pub fn command(id: &str, label: &str, intent: Intent) -> Block {
    Block(Part::Command(button(id, label), intent))
}
pub fn link(id: &str, label: &str, destination: &str) -> Block {
    command(id, label, Intent::push(destination))
}

impl Session {
    /// Compile all routes once. The first route is the home page.
    pub fn pages(id: &str, pages: impl IntoIterator<Item = Page>) -> Result<Self, PageError> {
        let mut compiler = Compiler::default();
        let mut ids = HashSet::new();
        let mut routes = Vec::new();
        for Page {
            id: key,
            title,
            root,
            initial,
            returning,
            chrome,
            layout: placement,
        } in pages
        {
            let err = |reason| PageError {
                path: format!("{id} / {key}"),
                reason,
            };
            if !crate::valid_id(&key) || !crate::valid_id(&title) {
                return Err(err(Reject::InvalidField));
            }
            if !ids.insert(key.clone()) {
                return Err(err(Reject::DuplicateId));
            }
            let start = compiler.fields.len();
            let first_gate = compiler.components.gates.len();
            let layout = compiler.compile(root, "", &title, 0)?;
            let fields = start..compiler.fields.len();
            for target in initial.iter().chain(&returning) {
                if !compiler.fields[fields.clone()]
                    .iter()
                    .any(|f| f.id == *target && !f.disabled)
                {
                    return Err(PageError {
                        path: format!("{key} / {target}"),
                        reason: Reject::Missing,
                    });
                }
            }
            routes.push(MountedPage {
                id: key,
                title,
                layout,
                fields,
                gates: first_gate..compiler.components.gates.len(),
                initial,
                returning,
                focus: None,
                chrome,
                placement,
            });
        }
        let first = routes.first().ok_or_else(|| PageError {
            path: id.into(),
            reason: Reject::Missing,
        })?;
        compiler.check_commands(&ids)?;
        let mut s =
            Session::new(id, &first.title, compiler.fields).map_err(|reason| PageError {
                path: id.into(),
                reason,
            })?;
        s.components = compiler.components;
        s.navigation.pages = routes;
        s.reset_navigation();
        Ok(s)
    }
}

impl Compiler {
    pub(super) fn check_commands(&self, pages: &HashSet<String>) -> Result<(), PageError> {
        for (key, command) in &self.components.commands {
            let invalid = match command {
                Intent::Navigate { page, .. } => !pages.contains(page),
                // A static button must not be able to trigger itself recursively.
                Intent::Field { .. }
                | Intent::Retry
                | Intent::Pick { .. }
                | Intent::Filter { .. } => true,
                _ => false,
            };
            if invalid {
                return Err(PageError {
                    path: format!("命令 / {key}"),
                    reason: Reject::InvalidField,
                });
            }
        }
        Ok(())
    }
}
