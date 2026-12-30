//! Third-party components share the same cells, form state and hit testing as built-ins.
//!
//! A component owns at most one focus stop in the form. Compose multiple
//! controls with layout builders when each should be reachable on its own.
//! Local coordinates are clipped; a component cannot target a neighbouring field.
//!
//!     use cellweft_core::prelude::*;
//!     struct Favorite;
//!     impl Widget for Favorite {
//!         fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
//!             let on = matches!(ctx.value(), Some(Value::Flag(true)));
//!             let star = if on { "[*] 收藏" } else { "[ ] 收藏" };
//!             p.text(0, 0, star, if ctx.focused { Tone::Accent } else { Tone::Foreground });
//!             // An omitted target defaults to the field's normal action and semantics.
//!         }
//!     }
//!     let root = control(Field::switch("star", "收藏", false), Favorite);
//!     let mut s = Session::page("shelf", "书架", root)?;
//!     s.send(Action::Activate)?;
//!     assert!(s.dirty());
//!     # Ok::<_, Box<dyn std::error::Error>>(())
pub use crate::grid::Painter;
use crate::{
    Action, Field, Form, Reject, Session, Value,
    grid::{Cells, Metrics},
    layout::Block,
};
use std::{collections::BTreeMap, rc::Rc};

/// Ephemeral widget-local view state. Reset on load/discard, never persisted.
/// Persisted values must go through the field, so validation and undo still work.
pub type State = BTreeMap<String, String>;

/// Read-only data used for both measurement and drawing. Measure in cells,
/// not pixels. A display-only component has no field.
pub struct Context<'a> {
    pub session: &'a Session,
    pub field: Option<&'a Field>,
    pub state: &'a State,
    pub focused: bool,
    pub width: u16,
    /// Height budget of the containing viewport, including scrolled rows.
    pub available_rows: usize,
    /// Rows from this component to the initial body fold, excluding page
    /// chrome. Zero for off-screen items. A hint, never a clipping bound.
    pub remaining_rows: usize,
    pub metrics: Metrics,
}
impl Context<'_> {
    pub fn value(&self) -> Option<Value> {
        self.field.and_then(|f| f.control.value())
    }
    pub fn row_height(&self) -> usize {
        self.metrics.min_h.into()
    }
    pub fn row(&self, index: usize) -> Cells {
        let h = self.row_height();
        Cells::new(0, index.saturating_mul(h), self.width, h)
    }
}

/// An accessible part of a bound control. Stable keys need only be unique
/// within this control. Labels, states and actions survive reflow.
pub struct Target {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) action: Action,
    pub(crate) current: bool,
    pub(crate) checked: Option<bool>,
    pub(crate) tab_stop: Option<bool>,
    pub(crate) disabled: bool,
    pub(crate) help: Option<String>,
}
impl Target {
    /// Stable across layout changes, array insertion and mount order.
    /// Only the field part needs escaping; keys may contain colons.
    pub fn id_for(field: &str, key: &str) -> String {
        let field = field.replace('%', "%25").replace(':', "%3A");
        format!("widget:{field}:{key}")
    }
    pub fn new(key: impl Into<String>, label: impl Into<String>, action: Action) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            action,
            current: false,
            checked: None,
            tab_stop: None,
            disabled: false,
            help: None,
        }
    }
    /// Reveal this part on keyboard navigation. It need not be checked.
    pub fn current(mut self, active: bool) -> Self {
        self.current = active;
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.checked = Some(selected);
        self
    }
    /// Opt a composite into roving keyboard focus. Exactly one enabled item
    /// should be a stop and arrow keys must reach every other choice. Avoid
    /// this for a set of unrelated actions such as previous/next buttons.
    pub fn tab_stop(mut self, active: bool) -> Self {
        self.tab_stop = Some(active);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }
}

/// The form, not the renderer, owns focus, edits and validation. A draw call
/// must be deterministic; use a registered animation for time-varying ink.
pub trait Widget: 'static {
    /// Definition checks run once, during page compilation.
    fn validate(&self) -> Result<(), Reject> {
        Ok(())
    }
    fn preferred_width(&self) -> u16 {
        0
    }
    /// Zero hides an optional display. Bound controls always receive a full target.
    fn measure(&self, ctx: &Context<'_>) -> usize {
        ctx.row_height()
    }
    fn draw(&self, ctx: &Context<'_>, painter: &mut Painter<'_>);
    /// Give decorative displays an empty description. Other displays should
    /// expose a concise alternative independent of width, timing and theme.
    fn describe(&self, _session: &Session, field: Option<&Field>, _state: &State) -> String {
        field.map_or_else(String::new, |f| f.control.formatted())
    }
    /// Map a key, tap or named command to an ordinary form action. Navigation,
    /// focus and direct writes are handled by the form. Local mutations are
    /// committed only if the returned action succeeds.
    fn input(
        &self,
        _form: &Form,
        _field: &Field,
        action: Action,
        _state: &mut State,
    ) -> Result<Action, Reject> {
        Ok(action)
    }
}

#[derive(Clone)]
pub(crate) struct Spec {
    pub(crate) widget: Rc<dyn Widget>,
    pub(crate) binding: Option<Box<Field>>,
}
impl std::fmt::Debug for Spec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Widget")
            .field("binding", &self.binding)
            .finish_non_exhaustive()
    }
}
/// A component without focus or actions.
pub fn widget(w: impl Widget) -> Block {
    crate::layout::mount(Spec {
        widget: Rc::new(w),
        binding: None,
    })
}
/// Bind a component to a validated, keyboard-accessible form field.
pub fn control(field: Field, w: impl Widget) -> Block {
    crate::layout::mount(Spec {
        widget: Rc::new(w),
        binding: Some(Box::new(field)),
    })
}

pub(crate) type Gate = (std::ops::Range<usize>, Rc<dyn Fn(&Session) -> bool>);
pub(crate) type ButtonLabel = Rc<dyn Fn(&Session) -> (String, Option<crate::ButtonCue>)>;
#[derive(Default)]
pub(crate) struct Registry {
    pub(crate) gates: Vec<Gate>,
    pub(crate) labels: Vec<(usize, ButtonLabel)>,
    pub(crate) directional_buttons: bool,
    pub(crate) commands: BTreeMap<String, crate::Intent>,
    pub(crate) conditions: Vec<(usize, Value, std::ops::Range<usize>)>,
    pub(crate) items: Vec<Mounted>,
    bindings: BTreeMap<usize, usize>,
}
pub(crate) struct Mounted {
    pub(crate) widget: Rc<dyn Widget>,
    pub(crate) binding: Option<usize>,
    pub(crate) state: State,
}
impl Registry {
    pub(crate) fn push(&mut self, widget: Rc<dyn Widget>, binding: Option<usize>) -> usize {
        let index = self.items.len();
        if let Some(i) = binding {
            self.bindings.insert(i, index);
        }
        self.items.push(Mounted {
            widget,
            binding,
            state: State::new(),
        });
        index
    }
    pub(crate) fn binding(&self, id: &str, form: &Form) -> Option<(usize, State)> {
        let index = *self.bindings.get(&form.index(id)?)?;
        Some((index, self.items[index].state.clone()))
    }
    pub(crate) fn reset(&mut self) {
        for mount in &mut self.items {
            mount.state.clear();
        }
    }
}
impl Mounted {
    pub(crate) fn field<'a>(&self, session: &'a Session) -> Option<&'a Field> {
        self.binding.map(|i| &session.form().fields()[i])
    }
    pub(crate) fn description(&self, session: &Session) -> String {
        self.widget
            .describe(session, self.field(session), &self.state)
            .replace(|c: char| c != '\n' && c.is_control(), " ")
    }
}

impl Form {
    /// Borrow the key of a choice or the contents of an editor without
    /// cloning the rest of the document.
    pub fn text(&self, id: &str) -> Option<&str> {
        match &self.get(id)?.control {
            crate::Control::Choice { value, .. } | crate::Control::Text { value, .. } => {
                Some(value)
            }
            _ => None,
        }
    }
    pub fn number(&self, id: &str) -> Option<i32> {
        match self.get(id)?.control {
            crate::Control::Stepper { value, .. } => Some(value),
            _ => None,
        }
    }
    pub fn flag(&self, id: &str) -> Option<bool> {
        match self.get(id)?.control {
            crate::Control::Switch { value } => Some(value),
            _ => None,
        }
    }
}

struct Drawing<F> {
    rows: u16,
    description: String,
    paint: F,
}
impl<F: Fn(&Context<'_>, &mut Painter<'_>) + 'static> Widget for Drawing<F> {
    fn measure(&self, _: &Context<'_>) -> usize {
        self.rows.into()
    }
    fn draw(&self, ctx: &Context<'_>, painter: &mut Painter<'_>) {
        (self.paint)(ctx, painter)
    }
    fn describe(&self, _: &Session, _: Option<&Field>, _: &State) -> String {
        self.description.clone()
    }
}

/// Inline, width-responsive drawing without defining a new type. Supply
/// an empty description for a purely decorative drawing.
///
///     use cellweft_core::prelude::*;
///     let line = drawing(1, "", |_, p| {
///         p.text(0, 0, &"=".repeat(p.width().into()), Tone::Muted);
///     });
pub fn drawing(
    rows: u16,
    description: impl Into<String>,
    paint: impl Fn(&Context<'_>, &mut Painter<'_>) + 'static,
) -> Block {
    widget(Drawing {
        rows,
        description: description.into(),
        paint,
    })
}
