//! Page stack, disclosure and opt-in resumption. View state and saved
//! documents have different lifetimes; neither contains executable callbacks.
use super::*;
use crate::{PageLayout, Presentation, layout::MountedPage};
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct Navigation {
    pub pages: Vec<MountedPage>,
    stack: Vec<usize>,
    pub(super) forward: Vec<usize>,
    submit: BTreeMap<String, String>,
    action_error: Option<String>,
}
impl Navigation {
    pub(crate) fn active(&self) -> Option<&MountedPage> {
        self.stack.last().map(|i| &self.pages[*i])
    }
    fn find(&self, id: &str) -> Result<usize, Reject> {
        self.pages
            .iter()
            .position(|p| p.id == id)
            .ok_or(Reject::Missing)
    }
    fn location(&self, field: usize) -> Option<usize> {
        self.pages.iter().position(|p| p.fields.contains(&field))
    }
}

/// Optional structural bookmark. This contains only registered names, never
/// query text, form values, tasks, editor buffers or widget-private state.
/// Persist separately from Document, and restore *after* loading it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bookmark {
    pub schema: u16,
    pub application: String,
    pub path: Vec<String>,
    pub focus: BTreeMap<String, String>,
    pub expanded: BTreeSet<String>,
}

impl Intent {
    /// Restore via a host's regular dispatch after loading a document.
    pub fn resume(state: Bookmark) -> Self {
        Self::Resume(Box::new(state))
    }
    pub fn push(page: impl Into<String>) -> Self {
        Self::Navigate {
            page: page.into(),
            replace: false,
        }
    }
    pub fn replace(page: impl Into<String>) -> Self {
        Self::Navigate {
            page: page.into(),
            replace: true,
        }
    }
}
impl Response {
    /// Reject a submit, expanding nested disclosures and focusing the field.
    /// A business condition is never overridden to reveal an error.
    pub fn invalid(id: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Invalid {
            id: id.into(),
            message: message.into(),
        }
    }
    pub fn push(page: impl Into<String>) -> Self {
        Self::Navigate {
            page: page.into(),
            replace: false,
        }
    }
    pub fn replace(page: impl Into<String>) -> Self {
        Self::Navigate {
            page: page.into(),
            replace: true,
        }
    }
}

impl Session {
    /// Submit only on explicit confirmation. Focus changes, draft restoration
    /// and Action::Set do not trigger the target action.
    pub fn submit_with(mut self, editor: &str, button: &str) -> Result<Self, Reject> {
        let i = self.form.index(editor).ok_or(Reject::Missing)?;
        let j = self.form.index(button).ok_or(Reject::Missing)?;
        if !matches!(
            self.form.fields()[i].control,
            Control::Text { .. } | Control::Stepper { .. }
        ) || !matches!(self.form.fields()[j].control, Control::Button)
            || self.navigation.location(i) != self.navigation.location(j)
        {
            return Err(Reject::InvalidField);
        }
        self.navigation.submit.insert(editor.into(), button.into());
        Ok(self)
    }
    pub(crate) fn submit_target(&self, editor: &str) -> Option<String> {
        self.navigation.submit.get(editor).cloned()
    }
    // A submit error may depend on several inputs. The first subsequent
    // edit retires it without touching independent document validation.
    pub(super) fn clear_action_error(&mut self) {
        if let Some(id) = self.navigation.action_error.take() {
            self.errors.remove(&id);
        }
    }
    pub(super) fn invalid_action(&mut self, id: String, message: String) -> Result<(), Reject> {
        let field = self.form.get(&id).ok_or(Reject::Missing)?;
        if !field.disabled && self.reveal(&id) {
            self.form.send(Some(&id), Action::Focus)?;
            if let std::collections::btree_map::Entry::Vacant(entry) = self.errors.entry(id.clone())
            {
                entry.insert(message.replace(char::is_control, " "));
                self.navigation.action_error = Some(id);
            }
        }
        self.notify(message, true);
        Ok(())
    }
    pub(crate) fn reset_navigation(&mut self) {
        self.navigation.action_error = None;
        self.navigation.forward.clear();
        self.navigation.stack.clear();
        if !self.navigation.pages.is_empty() {
            self.navigation.stack.push(0);
        }
        for page in &mut self.navigation.pages {
            page.focus = None
        }
        self.refresh_visibility();
        self.restore_page_focus();
    }
    pub(crate) fn refresh_visibility(&mut self) {
        let page = self.navigation.active();
        let range = page.map(|page| page.fields.clone());
        let rules = &self.components.gates;
        // A condition may guard only prose and therefore have an empty
        // field range. Track its owning route independently of field IDs.
        let active = page.map_or(0..rules.len(), |page| page.gates.clone());
        let mut gates = vec![false; rules.len()];
        for i in active {
            gates[i] = (rules[i].1)(self);
        }
        self.form
            .apply_conditions(&self.components.conditions, range, rules, gates);
        for (index, label) in &self.components.labels {
            if self.form.shown(*index) {
                let (text, cue) = label(self);
                self.form.label(*index, text, cue);
            }
        }
    }
    fn remember_focus(&mut self) {
        if let Some(i) = self.navigation.stack.last() {
            let page = &mut self.navigation.pages[*i];
            page.focus = page
                .returning
                .clone()
                .or_else(|| self.form.focus_id().map(str::to_owned));
        }
    }
    fn restore_page_focus(&mut self) {
        if let Some(page) = self.navigation.active() {
            self.form
                .restore_focus(page.focus.as_deref().or(page.initial.as_deref()))
        }
    }
    pub fn path(&self) -> impl Iterator<Item = &str> {
        self.navigation
            .stack
            .iter()
            .map(|i| self.navigation.pages[*i].id.as_str())
    }
    fn enter_page(&mut self) {
        self.view_identity = SessionToken::new();
        self.invalidate_panel();
        self.refresh_visibility();
        self.restore_page_focus();
        self.set_notice(format!("已进入{}", self.title()), false);
        self.layout_changed();
    }
    /// One retained frame per registered page. Revisiting a parent pops to
    /// it instead of building an unbounded loop of indistinguishable frames.
    pub(super) fn navigate(&mut self, id: &str, replace: bool) -> Result<(), Reject> {
        let next = self.navigation.find(id)?;
        self.navigation.forward.clear();
        if self.navigation.stack.last() == Some(&next) {
            self.refresh_view();
            return Ok(());
        }
        self.remember_focus();
        let stack = &mut self.navigation.stack;
        if let Some(pos) = stack.iter().position(|p| *p == next) {
            stack.truncate(pos + 1)
        } else {
            if replace {
                stack.pop();
            }
            stack.push(next)
        }
        self.enter_page();
        Ok(())
    }
    pub(super) fn go_home(&mut self) -> Result<(), Reject> {
        if self.navigation.pages.is_empty() {
            return Err(Reject::Missing);
        }
        self.navigation.forward.clear();
        if self.navigation.stack.as_slice() != [0] {
            self.remember_focus();
            self.navigation.stack.clear();
            self.navigation.stack.push(0);
            self.enter_page();
        }
        Ok(())
    }
    pub(super) fn disclosure_parent(&self) -> Option<&str> {
        let i = self.form.focus_index()?;
        self.components
            .conditions
            .iter()
            .rev()
            .find_map(|(driver, value, children)| {
                let f = &self.form.fields()[*driver];
                (f.presentation == Some(Presentation::Disclosure)
                    && (*driver == i || children.contains(&i))
                    && *value == Value::Flag(true)
                    && self.form.flag(&f.id) == Some(true)
                    && self.form.visible(&f.id))
                .then_some(f.id.as_str())
            })
    }
    pub(super) fn go_back(&mut self) -> Result<(), Reject> {
        if let Some(id) = self.disclosure_parent().map(str::to_owned) {
            self.field(Some(&id), Action::Set(Value::Flag(false)))?;
        } else if self.navigation.stack.len() > 1 {
            self.remember_focus();
            if let Some(page) = self.navigation.stack.pop() {
                self.navigation.forward.push(page);
            }
            self.enter_page();
        }
        Ok(())
    }

    /// Forward re-enters an actual page, never the command that opened it.
    /// A new navigation, edit or explicit restoration forks the path.
    pub(super) fn go_forward(&mut self) {
        if let Some(next) = self.navigation.forward.pop() {
            self.remember_focus();
            self.navigation.stack.push(next);
            self.enter_page();
        }
    }

    /// Locate an error/undo target. Try transient disclosures only. If a
    /// predicate still hides it, roll back all provisional route changes.
    pub(super) fn reveal(&mut self, id: &str) -> bool {
        if self.form.visible(id) {
            return true;
        }
        let Some(i) = self.form.index(id) else {
            return false;
        };
        let mut trial = self.form.clone();
        for (driver, wanted, children) in &self.components.conditions {
            if !children.contains(&i) {
                continue;
            }
            let field = &trial.fields()[*driver];
            if field.control.value().as_ref() != Some(wanted) {
                if !field.is_transient() {
                    return false;
                }
                let key = field.id.clone();
                if trial.send(Some(&key), Action::Set(wanted.clone())).is_err() {
                    return false;
                }
            }
        }
        let destination = self.navigation.location(i);
        let switching =
            destination.is_some() && destination.as_ref() != self.navigation.stack.last();
        let old_stack = self.navigation.stack.clone();
        if let Some(to) = destination.filter(|_| switching) {
            if let Some(pos) = old_stack.iter().position(|index| *index == to) {
                self.navigation.stack.truncate(pos + 1)
            } else {
                self.navigation.stack.push(to)
            }
        }
        let old = std::mem::replace(&mut self.form, trial);
        self.refresh_visibility();
        if !self.form.visible(id) {
            self.form = old;
            self.navigation.stack = old_stack;
            return false;
        }
        if switching {
            self.navigation.forward.clear();
            if let Some(from) = old_stack.last() {
                let page = &mut self.navigation.pages[*from];
                page.focus = page
                    .returning
                    .clone()
                    .or_else(|| old.focus_id().map(str::to_owned));
            }
            self.view_identity = SessionToken::new();
        }
        self.invalidate_panel();
        true
    }

    pub fn bookmark(&self) -> Bookmark {
        let mut focus = BTreeMap::new();
        for p in &self.navigation.pages {
            let selected = if p.id == self.page_id() {
                self.form.focus_id()
            } else {
                p.focus.as_deref()
            };
            if let Some(id) = selected {
                focus.insert(p.id.clone(), id.to_owned());
            }
        }
        Bookmark {
            schema: 1,
            application: self.id.clone(),
            path: self.path().map(str::to_owned).collect(),
            focus,
            expanded: self
                .form
                .fields()
                .iter()
                .filter(|f| {
                    f.presentation == Some(Presentation::Disclosure)
                        && self.form.flag(&f.id) == Some(true)
                })
                .map(|f| f.id.clone())
                .collect(),
        }
    }
    /// A bad bookmark has no effect. A previously focused but now hidden
    /// field is harmless and falls back to the first available control.
    pub fn restore_bookmark(&mut self, state: &Bookmark) -> Result<(), Reject> {
        if self.dialog.is_some() {
            return Err(Reject::Blocked);
        }
        if state.schema != 1
            || state.application != self.id
            || state.path.is_empty()
            || state.path.len() > self.navigation.pages.len()
        {
            return Err(Reject::InvalidField);
        }
        let mut stack = Vec::new();
        for key in &state.path {
            let index = self.navigation.find(key)?;
            if stack.contains(&index) {
                return Err(Reject::DuplicateId);
            }
            stack.push(index)
        }
        for (key, id) in &state.focus {
            let page = self.navigation.find(key)?;
            let field = self.form.index(id).ok_or(Reject::Missing)?;
            if self.navigation.location(field) != Some(page) {
                return Err(Reject::InvalidField);
            }
        }
        for key in &state.expanded {
            if self.form.get(key).and_then(|f| f.presentation) != Some(Presentation::Disclosure) {
                return Err(Reject::InvalidField);
            }
        }
        let mut form = self.form.clone();
        for f in self
            .form
            .fields()
            .iter()
            .filter(|f| f.presentation == Some(Presentation::Disclosure))
        {
            form.send(
                Some(&f.id),
                Action::Set(Value::Flag(state.expanded.contains(&f.id))),
            )?;
        }
        self.form = form;
        for p in &mut self.navigation.pages {
            p.focus = state.focus.get(&p.id).cloned();
        }
        self.navigation.stack = stack;
        self.navigation.forward.clear();
        self.enter_page();
        Ok(())
    }
    pub(crate) fn page_placement(&self) -> Option<PageLayout> {
        self.navigation.active().and_then(|p| p.placement)
    }
}
