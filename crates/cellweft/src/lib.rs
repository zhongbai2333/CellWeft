//! One form definition for terminal, transcript, and browser hosts.
//!
//!     use cellweft::{Field, Session, Action};
//!     let mut ui = Session::new("demo", "界面偏好", vec![
//!         Field::switch("wrap", "自动换行", true),
//!     ])?;
//!     ui.send(Action::Toggle)?;
//!     assert!(ui.dirty());
//!     # Ok::<_, cellweft::Reject>(())
//!
//! Use [run] in a binary to attach the platform host. Lower level integrations
//! can use [Session::send], [Session::screen] and the [grid] adapter directly.
#![forbid(unsafe_code)]
pub use cellweft_core::*;
pub use cellweft_ratatui as grid;
#[cfg(not(target_arch = "wasm32"))]
pub mod linear;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use cellweft_host::storage;
#[cfg(target_arch = "wasm32")]
mod web;

pub fn run(session: Session) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(not(target_arch = "wasm32"))]
    native::run(session)?;
    #[cfg(target_arch = "wasm32")]
    web::install(session);
    Ok(())
}
