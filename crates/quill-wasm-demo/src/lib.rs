//! Interactive browser WASM demo of Oxiplane's real GPUI UI over an offline
//! synthetic demo session.
//!
//! On native targets this crate only compiles [`tour`] so `cargo test` runs
//! the deterministic [`tour::DemoTourState`] unit tests without duplicating
//! Oxiplane's desktop UI build.

pub mod tour;

#[cfg(target_arch = "wasm32")]
#[path = "../../../src/oxi_assets.rs"]
mod oxi_assets;

#[cfg(target_arch = "wasm32")]
#[path = "../../../src/ui/mod.rs"]
mod ui;

#[cfg(target_arch = "wasm32")]
mod web_entry;

#[cfg(target_arch = "wasm32")]
pub use web_entry::start_oxi_demo;
