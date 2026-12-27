//! Oxi-style features: ghost mode, keeping deleted and edited messages,
//! and streamer mode.
//!
//! The behavior follows AyuGram Desktop's options (`ayu_settings.h`); the
//! code is Oxiplane's own. Design and limits: docs/decisions/oxi-features.md.
//!
//! - [`prefs`]: the switches. One process-wide set, read by the driver and
//!   the views wherever a request would go out.
//! - [`ghost`]: whose ghost mode it is, everyone's or each account's own.
//! - [`look`]: fonts, corners, marks and which buttons show.
//! - [`display`]: which parts of chats, the chat list and the icon show.
//! - [`options`]: the small options (peer IDs, seconds, questions before
//!   sending, hidden stories, ads and similar channels, local Premium).
//! - [`sending`]: sending without sound or a little later, and the question
//!   before a story.
//! - [`filters`]: messages hidden by the user's rules, a field of `Session`.
//! - [`kept`]: the messages kept per account, a field of `Session`, and
//!   [`kept_store`], the encrypted file they are saved in.
//! - [`chat_since`]: when the user joined a chat, for its profile.
//! - [`id_search`]: the chat list's search finds a chat by its id.
//! - `own_messages`: deleting everything you wrote in a group.
//! - [`details`], [`resend`], [`tools`]: the message tools and their switches
//!   (docs/decisions/oxi-message-tools.md).
#![deny(clippy::indexing_slicing)]

pub(crate) mod agent_deletes;
pub mod chat_since;
pub mod details;
pub mod display;
pub mod filters;
pub mod ghost;
pub mod id_search;
pub mod kept;
pub mod kept_store;
pub mod look;
pub mod options;
pub(crate) mod own_messages;
pub mod prefs;
pub mod remote_file_id;
pub mod resend;
pub mod sending;
pub mod tools;

pub use kept::{EditVersion, OxiState};
pub use prefs::{Hide, OxiPrefs, hides, prefs, set_shared_prefs, shared_prefs};
