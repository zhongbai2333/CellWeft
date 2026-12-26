//! Cooperative work. A host schedules bounded steps, or posts events from its
//! own worker. No thread, timer or executor is required in the shared model.
use crate::Values;
use serde::Serialize;
pub type Ticket = u32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    Progress(u8),
    Done(String),
    Failed(String),
}

pub enum Response {
    Message(String),
    Task {
        name: String,
        work: Box<dyn FnMut() -> Update>,
    },
}
impl Response {
    pub fn task(name: impl Into<String>, work: impl FnMut() -> Update + 'static) -> Self {
        Self::Task {
            name: name.into(),
            work: Box::new(work),
        }
    }
}
pub type Handler = Box<dyn Fn(&str, &Values) -> Response>;

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub ticket: Ticket,
    pub name: String,
    pub percent: u8,
}

pub(crate) struct Job {
    pub source: String,
    pub info: Progress,
    pub work: Box<dyn FnMut() -> Update>,
    pub announced: u8,
}
