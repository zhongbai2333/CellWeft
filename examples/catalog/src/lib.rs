//! Host-independent example applications. A new screen is registered once.
#[cfg(feature = "gallery")]
mod flow;
#[cfg(feature = "gallery")]
mod layers;
#[cfg(feature = "gallery")]
pub use layers::layers;
#[cfg(feature = "gallery")]
mod gallery;
#[cfg(feature = "gallery")]
pub use flow::flow;
#[cfg(feature = "gallery")]
pub use gallery::gallery;
#[cfg(feature = "gallery")]
mod tasks;
#[cfg(feature = "gallery")]
pub use tasks::{adjust, monitor};
mod profile;
mod settings;
mod studio;
pub use profile::profile;
pub use settings::settings;
pub use studio::studio;

pub fn application(id: &str) -> Option<cellweft_core::Session> {
    match id {
        #[cfg(feature = "gallery")]
        "gallery" => Some(gallery()),
        #[cfg(feature = "gallery")]
        "monitor" => Some(monitor()),
        #[cfg(feature = "gallery")]
        "adjust" => Some(adjust()),
        #[cfg(feature = "gallery")]
        "flow" => Some(flow()),
        #[cfg(feature = "gallery")]
        "layers" => Some(layers()),
        "studio" => Some(studio()),
        "settings" => Some(settings()),
        "profile" => Some(profile()),
        _ => None,
    }
}
