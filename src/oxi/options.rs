//! Oxi's small options: peer IDs in profiles, seconds in timestamps, a
//! question before a sticker, GIF or recording is sent, hiding stories, ads
//! and similar channels, and local Premium.
//!
//! [`SmallOptions`] is saved in `oxi_options.json` under Oxi's own
//! setting names. Until the app calls [`install`] every option is off
//! ([`SmallOptions::OFF`]), which is Oxiplane without them.
#![deny(clippy::indexing_slicing)]

use std::cell::Cell;
use std::sync::RwLock;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::ids::ChatId;
use crate::locks::{read_or_recover, write_or_recover};
use crate::settings::{AccountPaths, load_json_prefs, save_json_prefs};
use crate::telegram::envelope::ChatKind;

const FILE: &str = "oxi_options.json";

/// Which id a profile shows (stored as 0, 1, 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerIdDisplay {
    Hidden,
    /// The bare id of the user, group or channel.
    TelegramApi,
    /// The id bots use: `-id` for a group, `-100…` for a channel.
    BotApi,
}

impl Serialize for PeerIdDisplay {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(match self {
            Self::Hidden => 0,
            Self::TelegramApi => 1,
            Self::BotApi => 2,
        })
    }
}

impl<'de> Deserialize<'de> for PeerIdDisplay {
    /// An unknown number reads as the default, so it cannot cost the user
    /// the rest of the file.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match i64::deserialize(deserializer)? {
            0 => Self::Hidden,
            1 => Self::TelegramApi,
            _ => Self::BotApi,
        })
    }
}

/// The options, with Oxi's names and defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SmallOptions {
    pub show_peer_id: PeerIdDisplay,
    pub show_message_seconds: bool,
    pub sticker_confirmation: bool,
    pub gif_confirmation: bool,
    pub voice_confirmation: bool,
    pub round_confirmation: bool,
    pub disable_stories: bool,
    pub disable_ads: bool,
    /// The strip under "You joined this channel" starts collapsed.
    pub collapse_similar_channels: bool,
    /// No similar channels in a channel's profile.
    pub hide_similar_channels: bool,
    /// The sticker panel's search and categories list only stickers of sets
    /// the account added.
    pub search_added_stickers: bool,
    /// The sticker panel lists every recently used sticker, not the first
    /// rows of them.
    pub all_recent_stickers: bool,
    /// The account looks like a Premium one here. Limits, ads, prices and
    /// whatever else the server decides keep to the real status
    /// (`Session::has_paid_premium`).
    pub local_premium: bool,
}

impl SmallOptions {
    /// Oxiplane without the options.
    pub const OFF: Self = Self {
        show_peer_id: PeerIdDisplay::Hidden,
        show_message_seconds: false,
        sticker_confirmation: false,
        gif_confirmation: false,
        voice_confirmation: false,
        round_confirmation: false,
        disable_stories: false,
        disable_ads: false,
        collapse_similar_channels: false,
        hide_similar_channels: false,
        search_added_stickers: false,
        all_recent_stickers: false,
        local_premium: false,
    };

    /// Holds these options on the current thread until the guard drops, for
    /// tests.
    #[must_use]
    pub fn pin(self) -> PinGuard {
        PinGuard {
            previous: PINNED.with(|cell| cell.replace(Some(self))),
        }
    }
}

impl Default for SmallOptions {
    /// Oxi's defaults, for a settings file that names none of them.
    fn default() -> Self {
        Self {
            show_peer_id: PeerIdDisplay::BotApi,
            disable_ads: true,
            collapse_similar_channels: true,
            ..Self::OFF
        }
    }
}

static CURRENT: RwLock<SmallOptions> = RwLock::new(SmallOptions::OFF);

thread_local! {
    static PINNED: Cell<Option<SmallOptions>> = const { Cell::new(None) };
}

/// Restores the previous pin on drop.
pub struct PinGuard {
    previous: Option<SmallOptions>,
}

impl Drop for PinGuard {
    fn drop(&mut self) {
        PINNED.with(|cell| cell.set(self.previous));
    }
}

/// The options in force.
pub fn current() -> SmallOptions {
    PINNED
        .with(Cell::get)
        .unwrap_or_else(|| *read_or_recover(&CURRENT))
}

/// Puts `options` in force for the whole app, or for this thread alone while
/// it is pinned; [`save`] persists them.
pub fn install(options: SmallOptions) {
    if PINNED.with(Cell::get).is_some() {
        PINNED.with(|cell| cell.set(Some(options)));
    } else {
        *write_or_recover(&CURRENT) = options;
    }
}

/// Keeps the options for the calling thread alone from now on, all off
/// unless it already pinned some: tests run in parallel on threads of their
/// own.
#[doc(hidden)]
pub fn isolate_for_tests() {
    PINNED.with(|cell| cell.set(Some(cell.get().unwrap_or(SmallOptions::OFF))));
}

/// The saved options; a missing or corrupt file reads as the defaults.
pub fn load(paths: &AccountPaths) -> SmallOptions {
    load_json_prefs(paths, FILE)
}

pub fn save(paths: &AccountPaths, options: &SmallOptions) {
    save_json_prefs(paths, FILE, options);
}

/// The id a chat's profile shows, `None` while ids are hidden (AyuGram
/// `IDString`). TDLib's chat ids already are the Bot API's.
pub fn peer_id_text(chat_id: ChatId, kind: &ChatKind) -> Option<String> {
    let bare = match kind {
        ChatKind::Private { user_id } | ChatKind::Secret { user_id, .. } => {
            return user_id_text(user_id.0);
        }
        ChatKind::BasicGroup { basic_group_id } => *basic_group_id,
        ChatKind::Supergroup { supergroup_id, .. } => *supergroup_id,
        ChatKind::Unknown => return None,
    };
    match current().show_peer_id {
        PeerIdDisplay::Hidden => None,
        PeerIdDisplay::TelegramApi => Some(bare.to_string()),
        PeerIdDisplay::BotApi => Some(chat_id.0.to_string()),
    }
}

/// The id a user's profile shows: the same in both forms.
pub fn user_id_text(user_id: i64) -> Option<String> {
    (current().show_peer_id != PeerIdDisplay::Hidden).then(|| user_id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn showing(show_peer_id: PeerIdDisplay) -> PinGuard {
        SmallOptions {
            show_peer_id,
            ..SmallOptions::OFF
        }
        .pin()
    }

    #[test]
    fn an_empty_file_reads_as_the_defaults() {
        let read: SmallOptions = serde_json::from_str("{}").unwrap();
        assert_eq!(read, SmallOptions::default());
        assert!(read.disable_ads && read.collapse_similar_channels);
        assert!(!read.disable_stories && !read.local_premium);
        assert_eq!(read.show_peer_id, PeerIdDisplay::BotApi);
    }

    #[test]
    fn the_saved_names_and_numbers_stay() {
        let read: SmallOptions = serde_json::from_str(
            r#"{"showPeerId":1,"showMessageSeconds":true,"stickerConfirmation":true,
                "gifConfirmation":true,"voiceConfirmation":true,"roundConfirmation":true,
                "disableStories":true,"disableAds":false,"collapseSimilarChannels":false,
                "hideSimilarChannels":true,"searchAddedStickers":true,
                "allRecentStickers":true,"localPremium":true,"somethingElse":5}"#,
        )
        .unwrap();
        let expected = SmallOptions {
            show_peer_id: PeerIdDisplay::TelegramApi,
            show_message_seconds: true,
            sticker_confirmation: true,
            gif_confirmation: true,
            voice_confirmation: true,
            round_confirmation: true,
            disable_stories: true,
            disable_ads: false,
            collapse_similar_channels: false,
            hide_similar_channels: true,
            search_added_stickers: true,
            all_recent_stickers: true,
            local_premium: true,
        };
        assert_eq!(read, expected);
        let written = serde_json::to_string(&expected).unwrap();
        assert!(written.contains(r#""showPeerId":1"#), "{written}");
        assert_eq!(
            serde_json::from_str::<SmallOptions>(&written).unwrap(),
            expected
        );
        let odd: SmallOptions = serde_json::from_str(r#"{"showPeerId":9}"#).unwrap();
        assert_eq!(odd.show_peer_id, PeerIdDisplay::BotApi);
    }

    #[test]
    fn channels_and_groups_show_the_id_of_the_chosen_api() {
        let channel = ChatKind::Supergroup {
            supergroup_id: 1234,
            is_channel: true,
        };
        let group = ChatKind::BasicGroup { basic_group_id: 77 };
        let id = ChatId::from_supergroup(1234);
        {
            let _bot = showing(PeerIdDisplay::BotApi);
            assert_eq!(
                peer_id_text(id, &channel).as_deref(),
                Some("-1000000001234")
            );
            assert_eq!(peer_id_text(ChatId(-77), &group).as_deref(), Some("-77"));
            assert_eq!(user_id_text(5).as_deref(), Some("5"));
        }
        {
            let _bare = showing(PeerIdDisplay::TelegramApi);
            assert_eq!(peer_id_text(id, &channel).as_deref(), Some("1234"));
            assert_eq!(peer_id_text(ChatId(-77), &group).as_deref(), Some("77"));
            assert_eq!(user_id_text(5).as_deref(), Some("5"));
        }
        let _hidden = showing(PeerIdDisplay::Hidden);
        assert_eq!(peer_id_text(id, &channel), None);
        assert_eq!(user_id_text(5), None);
    }
}
