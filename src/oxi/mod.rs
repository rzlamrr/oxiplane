//! Oxi-style features: ghost mode, keeping deleted and edited messages,
//! and streamer mode.
//!
//! The behavior follows AyuGram Desktop's options (`ayu_settings.h`); the
//! code is Quill's own. Design and limits: docs/decisions/oxi-features.md.
//!
//! - [`prefs`]: the switches. One process-wide set, read by the driver and
//!   the views wherever a request would go out.
//! - [`look`]: fonts, corners, marks and which buttons show.
//! - [`kept`]: the messages kept per account, a field of `Session`.
#![deny(clippy::indexing_slicing)]

pub(crate) mod agent_deletes;
pub mod kept;
pub mod look;
pub mod prefs;

pub use kept::{EditVersion, OxiState};
pub use prefs::{Hide, OxiPrefs, hides, prefs, set_prefs};
