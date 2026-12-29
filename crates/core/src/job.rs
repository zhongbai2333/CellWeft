//! Cooperative work. A host schedules bounded steps, or posts events from its
//! own worker. No thread, timer or executor is required in the shared model.
use crate::{Form, Reject, Session, SessionToken, Values};
use serde::Serialize;
pub type Ticket = u32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    Progress(u8),
    Done(String),
    Failed(String),
}

/// A captured plan independent of the visible form. Only the head of the
/// bounded queue is stepped. Use a nonblocking poll or a small unit of work.
pub struct Background {
    pub(crate) name: String,
    pub(crate) key: Option<String>,
    pub(crate) work: Box<dyn FnMut() -> Update>,
    pub(crate) cancel: Option<Box<dyn FnOnce()>>,
}
impl Background {
    pub fn new(name: impl Into<String>, work: impl FnMut() -> Update + 'static) -> Self {
        Self {
            name: name.into(),
            key: None,
            work: Box::new(work),
            cancel: None,
        }
    }
    /// Opt into rejecting duplicate outstanding plans. An application key
    /// never appears in the scene, the document, or completed records.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
    /// Signal cancellation exactly once if an accepted plan is removed
    /// before a terminal report, including on discard, reload or teardown.
    pub fn on_cancel(mut self, cancel: impl FnOnce() + 'static) -> Self {
        self.cancel = Some(Box::new(cancel));
        self
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Completed,
    Failed,
    Cancelled,
}
#[derive(Clone, Debug, Serialize)]
pub struct TaskRecord {
    pub task: Progress,
    pub outcome: Outcome,
    pub message: String,
}
pub enum Response {
    /// A temporary choice or confirmation in the current page's context.
    #[cfg(feature = "overlays")]
    Popup(crate::Popup),
    #[cfg(feature = "overlays")]
    Toast(crate::Toast),
    #[cfg(feature = "components")]
    Navigate {
        page: String,
        replace: bool,
    },
    /// Recover from a rejected submit by bringing the affected field into view.
    #[cfg(feature = "components")]
    Invalid {
        id: String,
        message: String,
    },
    Background(Background),
    Message(String),
    Task {
        name: String,
        work: Box<dyn FnMut() -> Update>,
    },
}
impl Response {
    pub fn background(name: impl Into<String>, work: impl FnMut() -> Update + 'static) -> Self {
        Self::Background(Background::new(name, work))
    }
    pub fn task(name: impl Into<String>, work: impl FnMut() -> Update + 'static) -> Self {
        Self::Task {
            name: name.into(),
            work: Box::new(work),
        }
    }
}
pub type Handler = Box<dyn Fn(&str, &Values) -> Response>;
pub(crate) type FormHandler = Box<dyn Fn(&str, &Form) -> Result<Response, String>>;

/// A return address for workers sharing a queue between multiple pages.
/// Send a clone to the worker and return it with each update. The actual
/// session and its UI callbacks stay on the UI thread.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskToken {
    pub(crate) owner: SessionToken,
    pub(crate) ticket: Ticket,
}

impl TaskToken {
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }
    /// Check on the UI thread before publishing a worker's payload to a
    /// shared view cache. A token identifies one attempt in one live draft.
    pub fn is_current(&self, session: &Session) -> bool {
        session.token() == &self.owner
            && session
                .progress()
                .is_some_and(|job| job.ticket == self.ticket)
    }

    /// Reject responses from another session, a cancelled job or a prior
    /// attempt before applying the message to the current page.
    pub fn report(&self, session: &mut Session, update: Update) -> Result<(), Reject> {
        if session.token() != &self.owner {
            return Err(Reject::Stale);
        }
        session.report(self.ticket, update)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub ticket: Ticket,
    pub name: String,
    pub percent: u8,
}

pub(crate) struct Job {
    pub background: bool,
    pub key: Option<String>,
    pub cancel: Option<Box<dyn FnOnce()>>,
    // A task may finish after the user navigates elsewhere. The caller can
    // keep the task alive without authorizing a retry on the new selection.
    pub retry_source: Option<String>,
    pub info: Progress,
    pub work: Box<dyn FnMut() -> Update>,
    pub announced: u8,
}

impl Drop for Job {
    fn drop(&mut self) {
        if let Some(stop) = self.cancel.take() {
            stop();
        }
    }
}
