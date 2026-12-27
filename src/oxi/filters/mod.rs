//! Message filters: messages that match a regular expression, or that come
//! from a blocked or shadow-banned sender, are hidden on this device only.
//! Nothing is sent to Telegram and nothing is deleted.
//!
//! Works as AyuGram Desktop's message filters do: the text a filter sees,
//! the order of checks and the backup format are the same, so a filter
//! written for AyuGram works here and lists can be exchanged.
//!
//! - [`rules`]: what the user set up, one file for every account.
//! - [`engine`]: the rules compiled, and the decision for one text.
//! - [`text`]: the text of a message as filters see it.
//! - [`backup`]: import and export in AyuGram's JSON format.
//! - [`state`]: the copy a session holds, with who is blocked and which
//!   chats show their hidden messages for now.
//!
//! The session's questions (is this message hidden?) are in
//! `state/session_filters.rs`. Design: docs/decisions/message-filters.md.
#![deny(clippy::indexing_slicing)]

pub mod backup;
pub mod engine;
mod memo;
pub mod rules;
pub mod state;
pub mod text;

pub use engine::{Engine, check_pattern, current, install, literal_pattern};
pub use rules::{Exclusion, FilterId, RegexFilter, Rules, chat_ids_of, dialog_id};
pub use state::FilterState;
pub use text::FilterText;

#[cfg(test)]
mod tests;
