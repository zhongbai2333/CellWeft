//! Platform-independent form state. Hosts translate input into actions.
//! Labels are presentation text. Stable IDs are the contract for inspection.
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Next,
    Previous,
    Decrease,
    Increase,
    Toggle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Control {
    Switch(bool),
    Stepper {
        value: u16,
        max: u16,
        unit: &'static str,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub id: &'static str,
    pub label: &'static str,
    pub control: Control,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FormError {
    Empty,
    MissingName,
    DuplicateId(&'static str),
    OutOfRange(&'static str),
}

#[derive(Debug)]
pub struct Form {
    fields: Vec<Field>,
    focus: usize,
}

impl Form {
    pub fn new(fields: Vec<Field>) -> Result<Self, FormError> {
        if fields.is_empty() {
            return Err(FormError::Empty);
        }
        for (i, field) in fields.iter().enumerate() {
            if field.id.trim().is_empty() || field.label.trim().is_empty() {
                return Err(FormError::MissingName);
            }
            if fields[..i].iter().any(|other| field.id == other.id) {
                return Err(FormError::DuplicateId(field.id));
            }
            if matches!(field.control, Control::Stepper {value, max, ..} if value > max) {
                return Err(FormError::OutOfRange(field.id));
            }
        }
        Ok(Self { fields, focus: 0 })
    }

    pub fn fields(&self) -> &[Field] {
        &self.fields
    }
    pub fn focus(&self) -> usize {
        self.focus
    }
    pub fn current(&self) -> &Field {
        &self.fields[self.focus]
    }

    /// Return true only on a change, so adapters can suppress duplicate updates.
    pub fn dispatch(&mut self, action: Action) -> bool {
        let len = self.fields.len();
        match action {
            Action::Next | Action::Previous => {
                self.focus = if action == Action::Next {
                    (self.focus + 1) % len
                } else {
                    self.focus.checked_sub(1).unwrap_or(len - 1)
                };
                len > 1
            }
            _ => match &mut self.fields[self.focus].control {
                Control::Switch(on) => {
                    let old = *on;
                    *on = match action {
                        Action::Decrease => false,
                        Action::Increase => true,
                        _ => !old,
                    };
                    old != *on
                }
                Control::Stepper { value, max, .. } => {
                    let old = *value;
                    *value = match action {
                        Action::Decrease => old.saturating_sub(1),
                        Action::Increase => old.saturating_add(1).min(*max),
                        _ => old,
                    };
                    old != *value
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn step(value: u16) -> Field {
        Field {
            id: "steps",
            label: "步数",
            control: Control::Stepper {
                value,
                max: 2,
                unit: "步",
            },
        }
    }
    #[test]
    fn invalid_forms_fail_at_construction() {
        assert_eq!(Form::new(vec![]).unwrap_err(), FormError::Empty);
        assert_eq!(
            Form::new(vec![step(3)]).unwrap_err(),
            FormError::OutOfRange("steps")
        );
        assert_eq!(
            Form::new(vec![step(0), step(1)]).unwrap_err(),
            FormError::DuplicateId("steps")
        );
        assert_eq!(
            Form::new(vec![Field {
                label: " ",
                ..step(0)
            }])
            .unwrap_err(),
            FormError::MissingName
        );
    }
    #[test]
    fn limits_are_quiet() {
        let mut f = Form::new(vec![step(0)]).unwrap();
        for action in [Action::Previous, Action::Decrease, Action::Toggle] {
            assert!(!f.dispatch(action));
        }
        assert!(f.dispatch(Action::Increase));
        assert!(f.dispatch(Action::Increase));
        assert!(!f.dispatch(Action::Increase));
        assert_eq!(f.current(), &step(2));
    }
    #[test]
    fn focus_wraps_and_controls_keep_independent_values() {
        let mut f = Form::new(vec![
            step(1),
            Field {
                id: "wrap",
                label: "折行",
                control: Control::Switch(false),
            },
        ])
        .unwrap();
        assert!(f.dispatch(Action::Previous));
        assert_eq!(f.current().id, "wrap");
        assert!(f.dispatch(Action::Toggle));
        assert!(!f.dispatch(Action::Increase));
        f.dispatch(Action::Next);
        assert_eq!(f.current(), &step(1));
        f.dispatch(Action::Next);
        assert_eq!(f.current().control, Control::Switch(true));
    }
}
