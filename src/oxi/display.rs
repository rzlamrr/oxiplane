//! What chats, the chat list and the app's icon show: each part can be
//! switched off, or a rarely wanted one on.
//!
//! Saved in `oxi_display.json` with a process-wide copy, as [`super::prefs`]
//! does. Every default is Oxiplane as it is without these options, but for
//! `admin_buttons` and `channel_bar`, which start as in AyuGram.
#![deny(clippy::indexing_slicing)]

use crate::settings::{AccountPaths, load_json_prefs, save_json_prefs};
use crate::telegram::envelope::ChatKind;
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::sync::RwLock;

const FILE: &str = "oxi_display.json";

/// The wide button under a channel one follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "SavedChannelButton")]
pub enum ChannelButton {
    /// Its discussion group, with Mute beside it. Mute without a group.
    #[default]
    Discuss,
    /// Mute, with the discussion group beside it.
    Mute,
    Hidden,
}

impl ChannelButton {
    pub const ALL: [Self; 3] = [Self::Discuss, Self::Mute, Self::Hidden];
}

/// What a file may hold: a choice by name, or the switch it was before.
#[derive(Deserialize)]
#[serde(untagged)]
enum SavedChannelButton {
    Switch(bool),
    Name(String),
}

impl From<SavedChannelButton> for ChannelButton {
    fn from(saved: SavedChannelButton) -> Self {
        match saved {
            SavedChannelButton::Switch(false) => Self::Hidden,
            SavedChannelButton::Switch(true) => Self::default(),
            SavedChannelButton::Name(name) => match name.as_str() {
                "Mute" => Self::Mute,
                "Hidden" => Self::Hidden,
                _ => Self::default(),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayPrefs {
    /// Reactions: their chips, buttons, counters and notifications.
    pub channel_reactions: bool,
    pub group_reactions: bool,
    pub private_reactions: bool,
    /// The round button beside a post that forwards it.
    pub side_share: bool,
    /// How often a post was forwarded, beside its views.
    pub forward_counts: bool,
    /// Emoji statuses and Premium stars beside names.
    pub premium_marks: bool,
    /// Replies in the theme's accent, without the sender's color and emoji.
    pub plain_replies: bool,
    /// Deleted messages that were kept are drawn faint.
    pub fade_deleted: bool,
    /// Ask before a link whose text is not its address. A look-alike address
    /// is asked about either way.
    pub ask_before_links: bool,
    pub channel_bar: ChannelButton,
    /// Recent actions and Administrators in the header of a channel or group
    /// one runs.
    pub admin_buttons: bool,
    /// The hello sticker in an empty private chat.
    pub greeting_sticker: bool,
    /// Unread counts on the folder tabs.
    pub folder_counters: bool,
    /// The unread count on the taskbar, dock and tray icons.
    pub icon_count: bool,
    /// The tab of all chats, while there are folders.
    pub all_chats_tab: bool,
}

impl DisplayPrefs {
    pub const DEFAULT: Self = Self {
        channel_reactions: true,
        group_reactions: true,
        private_reactions: true,
        side_share: true,
        forward_counts: false,
        premium_marks: true,
        plain_replies: false,
        fade_deleted: false,
        ask_before_links: true,
        channel_bar: ChannelButton::Discuss,
        admin_buttons: true,
        greeting_sticker: true,
        folder_counters: true,
        icon_count: true,
        all_chats_tab: true,
    };

    /// Whether a chat of `kind` shows reactions.
    pub fn shows_reactions(&self, kind: &ChatKind) -> bool {
        match kind {
            ChatKind::Supergroup {
                is_channel: true, ..
            } => self.channel_reactions,
            ChatKind::Supergroup { .. } | ChatKind::BasicGroup { .. } => self.group_reactions,
            ChatKind::Private { .. } | ChatKind::Secret { .. } => self.private_reactions,
            ChatKind::Unknown => true,
        }
    }
}

impl Default for DisplayPrefs {
    fn default() -> Self {
        Self::DEFAULT
    }
}

static CURRENT: RwLock<DisplayPrefs> = RwLock::new(DisplayPrefs::DEFAULT);

thread_local! {
    /// This thread's own copy, once it is isolated.
    static LOCAL: Cell<Option<DisplayPrefs>> = const { Cell::new(None) };
}

/// Keep the options for the calling thread alone from now on, at their
/// defaults.
#[doc(hidden)]
pub fn isolate_for_tests() {
    let _ = LOCAL.try_with(|local| local.set(Some(DisplayPrefs::DEFAULT)));
}

/// The options now.
pub fn current() -> DisplayPrefs {
    let local = LOCAL.try_with(Cell::get).ok().flatten();
    local.unwrap_or_else(|| *crate::locks::read_or_recover(&CURRENT))
}

/// Replace the options for this process; [`save`] persists them.
pub fn set(prefs: DisplayPrefs) {
    let isolated = LOCAL
        .try_with(|local| {
            let isolated = local.get().is_some();
            if isolated {
                local.set(Some(prefs));
            }
            isolated
        })
        .unwrap_or(false);
    if !isolated {
        *crate::locks::write_or_recover(&CURRENT) = prefs;
    }
}

/// The saved options; a missing or corrupt file reads as the defaults.
pub fn load(paths: &AccountPaths) -> DisplayPrefs {
    load_json_prefs(paths, FILE)
}

pub fn save(paths: &AccountPaths, prefs: &DisplayPrefs) {
    save_json_prefs(paths, FILE, prefs);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reactions_are_chosen_by_the_kind_of_chat() {
        let channel = ChatKind::Supergroup {
            supergroup_id: 1,
            is_channel: true,
        };
        let group = ChatKind::Supergroup {
            supergroup_id: 1,
            is_channel: false,
        };
        let prefs = DisplayPrefs {
            channel_reactions: false,
            ..DisplayPrefs::DEFAULT
        };
        assert!(!prefs.shows_reactions(&channel));
        assert!(prefs.shows_reactions(&group));
        let prefs = DisplayPrefs {
            group_reactions: false,
            ..DisplayPrefs::DEFAULT
        };
        assert!(prefs.shows_reactions(&channel) && !prefs.shows_reactions(&group));
    }

    #[test]
    fn the_channel_button_reads_the_switch_it_was_before() {
        let read = |json: &str| {
            let prefs: DisplayPrefs = serde_json::from_str(json).unwrap();
            prefs.channel_bar
        };
        assert_eq!(read("{}"), ChannelButton::Discuss);
        assert_eq!(read(r#"{"channel_bar":true}"#), ChannelButton::Discuss);
        assert_eq!(read(r#"{"channel_bar":false}"#), ChannelButton::Hidden);
        assert_eq!(read(r#"{"channel_bar":"Later"}"#), ChannelButton::Discuss);
        for choice in ChannelButton::ALL {
            let saved = serde_json::to_string(&choice).unwrap();
            assert_eq!(
                serde_json::from_str::<ChannelButton>(&saved).unwrap(),
                choice
            );
        }
    }

    #[test]
    fn the_options_survive_their_file_and_a_missing_name() {
        let dir = crate::scratch::unique_dir("oxi-display");
        let paths = AccountPaths::for_root(&dir, &crate::ids::AccountKey::primary());
        assert_eq!(load(&paths), DisplayPrefs::DEFAULT);
        let odd = DisplayPrefs {
            all_chats_tab: false,
            forward_counts: true,
            ..DisplayPrefs::DEFAULT
        };
        save(&paths, &odd);
        assert_eq!(load(&paths), odd);
        let partial: DisplayPrefs = serde_json::from_str(r#"{"side_share":false}"#).unwrap();
        assert!(!partial.side_share && partial.premium_marks);
    }
}
