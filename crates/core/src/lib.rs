//! CellWeft shared UI model. No IO, clock, OS or browser dependencies.
#![forbid(unsafe_code)]
mod control;
mod form;
pub mod layout;
mod text;

pub use control::*;
pub use form::*;
pub use layout::{Block, Layout, PageError};
pub use text::*;
mod dialog;
mod job;
mod session;
mod theme;
pub use dialog::*;
pub use job::*;
pub use session::*;
pub use theme::*;

/// Common page builders, shared by the headless and full host crates.
pub mod prelude {
    pub use crate::{Art, Errors, Field, Response, Session, Update, Value, Values, layout::*};
}
