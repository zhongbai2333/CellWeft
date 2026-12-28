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
pub use cellweft_core::grid as surface;
pub use cellweft_core::*;
#[cfg(not(target_arch = "wasm32"))]
pub use cellweft_ratatui as grid;
#[cfg(not(target_arch = "wasm32"))]
pub mod linear;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use cellweft_host::storage;
#[cfg(not(target_arch = "wasm32"))]
pub use native::{TerminalOptions, run_interactive};
#[cfg(target_arch = "wasm32")]
mod web;

/// The version-matched grid painter and styles for a custom browser host.
/// Serve these bytes as an ES module and a stylesheet. The embedding app
/// owns transport, event validation, focus and accessible control bindings.
#[cfg(not(target_arch = "wasm32"))]
pub mod web_assets {
    /// Browser measurements, glyph painting and semantic target reconciliation.
    pub const GRID_JS: &str = include_str!("../../../web/grid.js");
    /// Layout and focus styles shared with the bundled WebAssembly host.
    pub const STYLES_CSS: &str = include_str!("../../../web/styles.css");
}

pub fn run(session: Session) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(not(target_arch = "wasm32"))]
    native::run(session)?;
    #[cfg(target_arch = "wasm32")]
    web::install(session);
    Ok(())
}
