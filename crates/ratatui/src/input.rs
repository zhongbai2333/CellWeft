use cellweft_core::{
    Action, Control, DialogKind, Editor, Intent, Motion, Reject, Session, Signal, Value,
};

/// Adapters discard operating system shortcuts before passing text to the editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Ctrl(char),
    Up,
    Down,
    PageUp,
    PageDown,
    Tab,
    BackTab,
    Backspace,
    Delete,
    Move(Motion, bool),
    Enter,
    Confirm,
    Escape,
    F1,
    F2,
    Paste(String),
}

#[derive(Default, Debug)]
pub struct Input {
    owner: Option<cellweft_core::SessionToken>,
    edit: Option<(String, Editor)>,
    search: Option<Editor>,
}

impl Input {
    pub(crate) fn belongs_to(&self, s: &Session) -> bool {
        self.owner.as_ref().is_none_or(|key| key == s.view_token())
    }
    pub(crate) fn bind(&mut self, s: &Session) -> Result<(), Reject> {
        if self.owner.as_ref() != Some(s.view_token()) {
            let stale = self.in_text();
            *self = Self {
                owner: Some(s.view_token().clone()),
                ..Self::default()
            };
            if stale {
                return Err(Reject::Stale);
            }
        }
        Ok(())
    }
    pub fn editing(&self) -> Option<(&str, &Editor)> {
        self.edit.as_ref().map(|(id, e)| (id.as_str(), e))
    }
    pub(crate) fn multiline_mut(&mut self) -> Option<&mut Editor> {
        self.edit.as_mut().map(|(_, e)| e).filter(|e| e.multiline())
    }
    pub fn search(&self) -> Option<&Editor> {
        self.search.as_ref()
    }
    pub fn in_text(&self) -> bool {
        self.edit.is_some() || self.search.is_some()
    }
    pub fn selection(&self) -> Option<&str> {
        self.edit
            .as_ref()
            .map(|(_, e)| e)
            .or(self.search.as_ref())
            .map(Editor::selected)
            .filter(|s| !s.is_empty())
    }
    pub fn commit(&mut self, session: &mut Session) -> Result<(), Reject> {
        self.finish_edit(session, false).map(|_| ())
    }
    fn finish_edit(&mut self, session: &mut Session, submit: bool) -> Result<Signal, Reject> {
        self.bind(session)?;
        if let Some((id, editor)) = &self.edit {
            let field = session.form().get(id).ok_or(Reject::Missing)?;
            let value = match &field.control {
                Control::Stepper { .. } => {
                    Value::Number(editor.text().trim().parse().map_err(|_| Reject::Integer)?)
                }
                _ => Value::Text(editor.text().to_owned()),
            };
            let signal = if submit {
                session.submit(id, value)?
            } else {
                session.send(Intent::on(id, Action::Set(value)))?
            };
            self.edit = None;
            return Ok(signal);
        }
        Ok(Signal::None)
    }

    /// A direct adapter action first commits pending edits. Escape in the
    /// editor is handled separately so it can abandon a single draft.
    pub fn issue(&mut self, s: &mut Session, intent: Intent) -> Result<Signal, Reject> {
        self.commit(s)?;
        let result = s.send(intent);
        if matches!(result, Ok(Signal::BeginEdit)) {
            let f = s.form().current().ok_or(Reject::NoFocus)?;
            let editor = match &f.control {
                Control::Text {
                    value,
                    limit,
                    multiline,
                } => Editor::with_lines(value, *limit, *multiline)?,
                Control::Stepper { value, .. } => {
                    let mut number = Editor::new(&value.to_string(), 12)?;
                    number.select_all();
                    number
                }
                _ => return Err(Reject::Unsupported),
            };
            self.edit = Some((f.id.clone(), editor));
        }
        if let Some(dialog) = s.dialog().filter(|d| d.kind == DialogKind::Palette) {
            if self
                .search
                .as_ref()
                .is_none_or(|e| e.text() != dialog.query)
            {
                self.search = Some(Editor::new(&dialog.query, 80)?);
            }
        } else {
            self.search = None;
        }
        result
    }

    pub fn place_caret(&mut self, width: u16, col: u16, extend: bool) {
        if let Some(editor) = self.edit.as_mut().map(|(_, e)| e).or(self.search.as_mut()) {
            editor.move_to_column(width, col, extend);
        }
    }

    pub fn key(&mut self, s: &mut Session, key: Key) -> Result<Signal, Reject> {
        self.bind(s)?;
        use Key::*;
        if self.edit.is_some() {
            match key {
                Escape => {
                    self.edit = None;
                    s.notify("已取消本次输入", false);
                    return Ok(Signal::None);
                }
                Enter if self.edit.as_ref().unwrap().1.multiline() => {
                    self.edit.as_mut().unwrap().1.insert("\n")?;
                    return Ok(Signal::None);
                }
                Ctrl('d') | Enter | Confirm => return self.finish_edit(s, true),
                Tab | BackTab | Up | Down | Ctrl('s') => self.commit(s)?,
                _ => {
                    Self::edit_key(&mut self.edit.as_mut().unwrap().1, key)?;
                    return Ok(Signal::None);
                }
            }
        }
        if s.dialog().is_some() {
            let intent = match key {
                Escape => Intent::Back,
                Enter => Action::Activate.into(),
                Down | Tab => Action::Next.into(),
                Up | BackTab => Action::Previous.into(),
                _ if self.search.is_some() => {
                    let editor = self.search.as_mut().unwrap();
                    let before = editor.text().to_owned();
                    Self::edit_key(editor, key)?;
                    if before == editor.text() {
                        return Ok(Signal::None);
                    }
                    Intent::Filter {
                        query: editor.text().into(),
                    }
                }
                Char(' ') => Action::Activate.into(),
                _ => return Ok(Signal::None),
            };
            return self.issue(s, intent);
        }
        let intent = match key {
            Escape if s.can_go_back() => Intent::Back,
            Char('q') | Ctrl('c') | Escape => Intent::Quit,
            Char('j') if s.has_task_center() => Intent::Tasks,
            Char(']') if s.can_go_forward() => Intent::Forward,
            Ctrl('s') => Intent::Save,
            Ctrl('r') => Intent::Discard,
            Ctrl('z') => Intent::Undo,
            Ctrl('y') => Intent::Redo,
            Char('/') | Ctrl('p') | Ctrl('k') => Intent::Palette,
            Char('?') | F1 => Intent::Help,
            Char('v') if s.panel_title().is_some() => Intent::Panel,
            F2 => Intent::CycleTheme,
            Char('x') if s.progress().is_some() => Intent::CancelTask,
            Down | Tab => Action::Next.into(),
            Up | BackTab => Action::Previous.into(),
            Move(Motion::Left, _) | Char('-') => Action::Decrease.into(),
            Move(Motion::Right, _) | Char('+') => Action::Increase.into(),
            Enter | Char(' ') => Action::Activate.into(),
            Paste(text)
                if matches!(
                    s.form().current().map(|f| &f.control),
                    Some(Control::Text { .. } | Control::Stepper { .. })
                ) =>
            {
                self.issue(s, Action::Activate.into())?;
                return self.key(s, Paste(text));
            }
            _ => return Ok(Signal::None),
        };
        self.issue(s, intent)
    }
    fn edit_key(e: &mut Editor, key: Key) -> Result<(), Reject> {
        use Key::*;
        match key {
            Char(c) if !c.is_control() => e.insert(&c.to_string())?,
            Paste(text) if e.multiline() => {
                e.insert(&text.replace("\r\n", "\n").replace('\r', "\n"))?
            }
            Paste(text) => e.insert(&text)?,
            Move(m, extend) => e.move_cursor(m, extend),
            Ctrl('a') => e.select_all(),
            Ctrl('z') => e.undo(),
            Ctrl('y') => e.redo(),
            Backspace => e.delete(true),
            Delete => e.delete(false),
            _ => {}
        }
        Ok(())
    }
}
