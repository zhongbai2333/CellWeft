use crate::{Action, Change, Field, Operation, Reject, Values};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Form {
    #[cfg(feature = "components")]
    hidden: Vec<bool>,
    #[cfg(feature = "components")]
    gates: Vec<bool>,
    fields: Vec<Field>,
    positions: HashMap<String, usize>,
    focus: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Node<'a> {
    #[serde(flatten)]
    pub field: &'a Field,
    pub role: &'static str,
    pub focused: bool,
    pub actions: Vec<Operation>,
    pub display: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expanded: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct Snapshot<'a> {
    pub focus: Option<&'a str>,
    pub nodes: Vec<Node<'a>>,
}

impl Form {
    pub fn new(fields: Vec<Field>) -> Result<Self, Reject> {
        let mut positions = HashMap::new();
        for (i, f) in fields.iter().enumerate() {
            f.validate()?;
            if positions.insert(f.id.clone(), i).is_some() {
                return Err(Reject::DuplicateId);
            }
        }
        let focus = fields.iter().find(|f| !f.disabled).map(|f| f.id.clone());
        Ok(Self {
            #[cfg(feature = "components")]
            hidden: Vec::new(),
            #[cfg(feature = "components")]
            gates: Vec::new(),
            fields,
            positions,
            focus,
        })
    }
    pub fn visible(&self, id: &str) -> bool {
        self.positions.get(id).is_some_and(|i| self.shown(*i))
    }
    pub(crate) fn shown(&self, index: usize) -> bool {
        #[cfg(feature = "components")]
        if self.hidden.get(index) == Some(&true) {
            return false;
        }
        let _ = index;
        true
    }
    #[cfg(feature = "components")]
    pub(crate) fn gate(&self, index: usize) -> bool {
        self.gates.get(index) == Some(&true)
    }
    #[cfg(feature = "components")]
    pub(crate) fn label(&mut self, index: usize, label: String, cue: Option<crate::ButtonCue>) {
        self.fields[index].style.button_cue = cue;
        if crate::valid_id(&label) {
            self.fields[index].label = label;
        } else {
            self.fields[index].label = self.fields[index].id.clone();
        }
    }
    #[cfg(feature = "components")]
    pub(crate) fn restore_focus(&mut self, id: Option<&str>) {
        self.focus = id
            .and_then(|key| self.get(key).filter(|f| !f.disabled && self.visible(&f.id)))
            .or_else(|| {
                self.fields
                    .iter()
                    .enumerate()
                    .find(|(i, f)| self.shown(*i) && !f.disabled)
                    .map(|(_, f)| f)
            })
            .map(|field| field.id.clone());
    }
    #[cfg(feature = "components")]
    pub(crate) fn apply_conditions(
        &mut self,
        guards: &[(usize, crate::Value, std::ops::Range<usize>)],
        range: Option<std::ops::Range<usize>>,
        rules: &[crate::component::Gate],
        states: Vec<bool>,
    ) {
        if guards.is_empty() && rules.is_empty() && range.is_none() {
            return;
        }
        self.gates = states;
        self.hidden.clear();
        self.hidden.resize(self.fields.len(), range.is_some());
        if let Some(visible) = range {
            self.hidden[visible].fill(false);
        }
        for ((fields, _), shown) in rules.iter().zip(&self.gates) {
            if !shown {
                self.hidden[fields.clone()].fill(true);
            }
        }
        for (i, value, children) in guards {
            if self.hidden[*i] || self.fields[*i].control.value().as_ref() != Some(value) {
                self.hidden[children.clone()].fill(true);
            }
        }
        if self.focus_index().is_none_or(|i| !self.shown(i)) {
            self.focus = self
                .fields
                .iter()
                .enumerate()
                .find(|(i, f)| self.shown(*i) && !f.disabled)
                .map(|(_, f)| f.id.clone());
        }
    }
    /// One-based position among visible fields, or zero without focus.
    pub fn position(&self) -> (usize, usize) {
        let focus = self.focus_index();
        #[cfg(feature = "components")]
        if !self.hidden.is_empty() {
            let (mut current, mut count) = (0, 0);
            for (i, hidden) in self.hidden.iter().enumerate() {
                if !hidden {
                    count += 1;
                    if Some(i) == focus {
                        current = count;
                    }
                }
            }
            return (current, count);
        }
        (focus.map_or(0, |i| i + 1), self.fields.len())
    }
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }
    #[cfg(feature = "components")]
    pub(crate) fn index(&self, id: &str) -> Option<usize> {
        self.positions.get(id).copied()
    }
    pub fn get(&self, id: &str) -> Option<&Field> {
        self.positions.get(id).map(|&i| &self.fields[i])
    }
    pub fn focus_id(&self) -> Option<&str> {
        self.focus.as_deref()
    }
    pub fn focus_index(&self) -> Option<usize> {
        self.focus_id().and_then(|k| self.positions.get(k)).copied()
    }
    pub fn current(&self) -> Option<&Field> {
        self.focus_index().map(|i| &self.fields[i])
    }

    /// A failed replacement leaves the entire current form untouched.
    pub fn replace(&mut self, fields: Vec<Field>) -> Result<(), Reject> {
        let mut next = Self::new(fields)?;
        if let Some(id) = self.focus_id() {
            if next.get(id).is_some_and(|f| !f.disabled) {
                next.focus = Some(id.into());
            } else {
                // First surviving successor in the original tab order, then predecessor.
                let i = self.focus_index().expect("focused field");
                let fallback = self.fields[i + 1..]
                    .iter()
                    .chain(self.fields[..i].iter().rev())
                    .find(|f| next.get(&f.id).is_some_and(|v| !v.disabled));
                if let Some(f) = fallback {
                    next.focus = Some(f.id.clone())
                }
            }
        }
        *self = next;
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> Result<(), Reject> {
        let i = *self.positions.get(id).ok_or(Reject::Missing)?;
        let mut next = self.fields.clone();
        next.remove(i);
        self.replace(next)
    }

    pub fn set_disabled(&mut self, id: &str, disabled: bool) -> Result<(), Reject> {
        let i = *self.positions.get(id).ok_or(Reject::Missing)?;
        let mut next = self.fields.clone();
        next[i].disabled = disabled;
        self.replace(next)
    }

    pub fn snapshot(&self) -> Snapshot<'_> {
        Snapshot {
            focus: self.focus_id(),
            nodes: self
                .fields
                .iter()
                .filter(|field| self.visible(&field.id))
                .map(|field| Node {
                    field,
                    role: if field.expanded().is_some() {
                        "button"
                    } else {
                        field.control.role()
                    },
                    expanded: field.expanded(),
                    focused: self.focus_id() == Some(field.id.as_str()),
                    actions: field.actions(),
                    display: field.control.formatted(),
                })
                .collect(),
        }
    }

    /// Values for storage, validation and callbacks that take `&Values`.
    /// Form-aware callbacks can also read transient fields via [Self::get].
    pub fn values(&self) -> Values {
        self.fields
            .iter()
            .filter(|f| !f.is_transient())
            .filter_map(|f| f.control.value().map(|value| (f.id.clone(), value)))
            .collect()
    }

    // Session fields keep their definition order for the lifetime of a
    // session. Restore only trusted factory values on a private draft.
    pub(crate) fn restore_defaults(
        &mut self,
        defaults: &[Option<crate::Value>],
    ) -> Result<(), Reject> {
        if self.fields.len() != defaults.len() {
            return Err(Reject::InvalidField);
        }
        for (field, value) in self.fields.iter_mut().zip(defaults) {
            if let Some(value) = value
                && field.control.value().as_ref() != Some(value)
            {
                field.control.apply(Action::Set(value.clone()))?;
            }
        }
        Ok(())
    }

    /// Apply a saved document atomically. Unknown fields and invalid values
    /// reject the whole document. Non-editable values cannot be overwritten.
    pub fn merge(&mut self, values: &Values) -> Result<(), Reject> {
        let mut next = self.clone();
        for (id, value) in values {
            let field = next.get(id).ok_or(Reject::Missing)?;
            if field.is_transient() {
                return Err(Reject::InvalidField);
            }
            if field.control.value().as_ref() == Some(value) {
                continue;
            }
            next.send(Some(id), Action::Set(value.clone()))?;
        }
        next.focus.clone_from(&self.focus);
        *self = next;
        Ok(())
    }

    pub fn dispatch(&mut self, action: Action) -> Result<Change, Reject> {
        self.send(None, action)
    }

    pub fn send(&mut self, target: Option<&str>, action: Action) -> Result<Change, Reject> {
        let id = target.or(self.focus_id()).ok_or(Reject::NoFocus)?;
        let index = *self.positions.get(id).ok_or(Reject::Missing)?;
        let before = self.focus_index();
        if self.fields[index].disabled {
            return Err(Reject::Disabled);
        }
        let (next, result) = match action {
            Action::Next | Action::Previous => {
                let len = self.fields.len();
                let i = (1..=len)
                    .map(|d| {
                        if action == Action::Next {
                            (index + d) % len
                        } else {
                            (index + len - d) % len
                        }
                    })
                    .find(|i| self.shown(*i) && !self.fields[*i].disabled)
                    .ok_or(Reject::NoFocus)?;
                (i, Change::Unchanged)
            }
            Action::Focus => (index, Change::Unchanged),
            _ => {
                let f = &mut self.fields[index];
                if f.read_only {
                    return Err(Reject::ReadOnly);
                }
                (index, f.control.apply(action)?)
            }
        };
        if Some(next) != before {
            self.focus = Some(self.fields[next].id.clone());
            if result == Change::Unchanged {
                return Ok(Change::Focused);
            }
        }
        Ok(result)
    }
}
