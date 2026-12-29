use crate::{Action, Intent, Reject};
use serde::Serialize;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogKind {
    #[cfg(feature = "overlays")]
    Popup,
    #[cfg(feature = "overlays")]
    Splash,
    Tasks,
    Task,
    Records,
    Palette,
    Discard,
    Quit,
    Help,
    Panel,
    Choose,
}

#[derive(Debug, Clone)]
pub(crate) enum Decision {
    #[cfg(feature = "overlays")]
    Command(String),
    Send(Intent),
    Discard,
    Quit,
}

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub label: String,
    pub hint: String,
    #[serde(skip)]
    pub(crate) decision: Decision,
    /// Persistent value when browsing a choice. Independent of the dialog cursor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
}
impl Entry {
    pub(crate) fn new(label: impl Into<String>, hint: impl Into<String>, intent: Intent) -> Self {
        Self {
            label: label.into(),
            hint: hint.into(),
            checked: None,
            decision: Decision::Send(intent),
        }
    }
    pub(crate) fn confirmation(quit: bool) -> Self {
        Self {
            label: if quit {
                "放弃并退出"
            } else {
                "放弃修改"
            }
            .into(),
            hint: String::new(),
            checked: None,
            decision: if quit {
                Decision::Quit
            } else {
                Decision::Discard
            },
        }
    }
}

/// The underlying form keeps its focus while this scope owns interaction.
#[derive(Debug, Serialize)]
pub struct Dialog {
    #[cfg(feature = "overlays")]
    #[serde(skip)]
    pub(crate) overlay: Option<crate::OverlayStyle>,
    #[cfg(feature = "overlays")]
    #[serde(skip)]
    pub(crate) splash: Option<crate::Splash>,
    pub kind: DialogKind,
    #[serde(skip)]
    pub(crate) from_tasks: bool,
    #[serde(skip)]
    pub(crate) ticket: Option<crate::Ticket>,
    pub title: String,
    pub body: String,
    #[serde(skip)]
    pub(crate) paragraphs: Vec<crate::Paragraph>,
    pub query: String,
    pub items: Vec<Entry>,
    pub index: usize,
    #[serde(skip)]
    all: Vec<Entry>,
}
impl Dialog {
    pub(crate) fn new(
        kind: DialogKind,
        title: impl Into<String>,
        body: impl Into<String>,
        entries: Vec<Entry>,
    ) -> Self {
        Self {
            kind,
            #[cfg(feature = "overlays")]
            overlay: None,
            #[cfg(feature = "overlays")]
            splash: None,
            from_tasks: false,
            ticket: None,
            title: title.into(),
            body: body.into(),
            paragraphs: Vec::new(),
            query: String::new(),
            index: 0,
            items: entries.clone(),
            all: entries,
        }
    }
    pub(crate) fn filter(&mut self, query: String) -> Result<(), Reject> {
        if self.kind != DialogKind::Palette {
            return Err(Reject::Unsupported);
        }
        crate::text::validate(&query, 80)?;
        let needle = query.trim().to_lowercase();
        self.items = self
            .all
            .iter()
            .filter(|entry| {
                entry.label.to_lowercase().contains(&needle)
                    || entry.hint.to_lowercase().contains(&needle)
            })
            .cloned()
            .collect();
        self.query = query;
        self.index = 0;
        Ok(())
    }
    pub(crate) fn navigate(&mut self, action: Action) -> Result<(), Reject> {
        let len = self.items.len();
        if len == 0 {
            return Err(Reject::NoFocus);
        }
        self.index = match action {
            Action::Next => (self.index + 1) % len,
            Action::Previous => self.index.checked_sub(1).unwrap_or(len - 1),
            _ => return Err(Reject::Blocked),
        };
        Ok(())
    }
}
