use crate::{Action, Change, Field, Operation, Reject, Values};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Form {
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
            fields,
            positions,
            focus,
        })
    }
    pub fn fields(&self) -> &[Field] {
        &self.fields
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
                .map(|field| Node {
                    field,
                    role: field.control.role(),
                    focused: self.focus_id() == Some(field.id.as_str()),
                    actions: field.actions(),
                    display: field.control.formatted(),
                })
                .collect(),
        }
    }

    pub fn values(&self) -> Values {
        self.fields
            .iter()
            .filter_map(|f| f.control.value().map(|value| (f.id.clone(), value)))
            .collect()
    }

    /// Apply a saved document atomically. Unknown fields and invalid values
    /// reject the whole document. Non-editable values cannot be overwritten.
    pub fn merge(&mut self, values: &Values) -> Result<(), Reject> {
        let mut next = self.clone();
        for (id, value) in values {
            let field = next.get(id).ok_or(Reject::Missing)?;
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
                    .find(|i| !self.fields[*i].disabled)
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
