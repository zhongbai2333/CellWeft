//! Host-independent example applications. A new screen is registered once.
mod profile;
mod settings;
mod studio;
pub use profile::profile;
pub use settings::settings;
pub use studio::studio;

pub fn application(id: &str) -> Option<cellweft_core::Session> {
    match id {
        "studio" => Some(studio()),
        "settings" => Some(settings()),
        "profile" => Some(profile()),
        _ => None,
    }
}
