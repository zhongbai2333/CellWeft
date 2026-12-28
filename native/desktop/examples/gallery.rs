#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod common;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    common::run("gallery")
}
