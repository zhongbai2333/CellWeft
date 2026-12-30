//! CellWeft shared UI model. No IO, clock, OS or browser dependencies.
#![forbid(unsafe_code)]
#[cfg(feature = "motion")]
pub mod animation;
#[cfg(feature = "art")]
pub mod art;
#[cfg(feature = "components")]
pub mod component;
mod control;
mod form;
pub mod grid;
#[cfg(feature = "motion")]
pub use grid::Transitions;
pub mod layout;
mod text;
#[cfg(feature = "widgets")]
pub mod widgets;

pub use control::*;
pub use form::*;
pub use layout::{
    Align, Block, Composition, Hierarchy, Layout, PageError, PageLayout, PageSpec, Paragraph,
    Section, TextStyle, Workspace,
};
pub use text::*;
mod dialog;
#[cfg(feature = "overlays")]
mod overlays;
#[cfg(feature = "overlays")]
pub use overlays::*;
mod job;
mod session;
mod style;
mod theme;
pub use dialog::*;
pub use job::*;
pub use session::*;
pub use style::*;
pub use theme::*;

/// Common page builders, shared by the headless and full host crates.
pub mod prelude {
    #[cfg(feature = "components")]
    pub use crate::ButtonCue;
    #[cfg(feature = "motion")]
    pub use crate::Transitions;
    #[cfg(feature = "motion")]
    pub use crate::animation::{Animation, Ease, Keyframes, Repeat, Sample, Tween};
    #[cfg(feature = "art")]
    pub use crate::art::*;
    #[cfg(feature = "components")]
    pub use crate::component::{Context, Painter, State, Target, Widget, control, drawing, widget};
    #[cfg(feature = "widgets")]
    pub use crate::widgets::*;
    pub use crate::{
        Action, Background, Chrome, Control, Intent, Outcome, Reject, blocks, grid::Cells,
    };
    pub use crate::{
        Art, Border, Cues, Density, Errors, Field, FieldStyle, Highlight, Response, Session, Style,
        SwitchStyle, Symbols, THEMES, Theme, Tone, Toolbar, Update, Value, Values, layout::*,
    };
    #[cfg(feature = "overlays")]
    pub use crate::{Dock, OverlayStyle, Placement, Popup, Splash, Toast};
}
