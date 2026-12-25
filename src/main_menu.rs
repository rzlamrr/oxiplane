//! Main menu rules that need no UI (tdesktop `window/window_main_menu.cpp`).
//!
//! tdesktop's menu opens with My Profile, then New Group / New Channel,
//! Contacts, Calls, Saved Messages, Settings and a Night Mode switch.
//! The menu lists its entries in groups ([`Group`]), filterable, and leaves
//! out the ones the window already shows elsewhere ([`Entry`] says where).
//! The switch flips between the day and night theme in one step, which is
//! what `night_mode_toggle` decides from the theme in effect.
#![deny(clippy::indexing_slicing)]

use crate::settings::{AutoNight, ThemeChoice};

/// One row of the main menu ([`entries`] has the display order).
///
/// Left out on purpose, because the window already shows them:
/// Saved Messages (pinned in the chat list, and in search), New story (the
/// "+" of the stories strip), New supergroup (tdesktop has only New Group;
/// TDLib upgrades a group as it grows), New secret chat (a contact's
/// profile menu, as in tdesktop) and New Community (a button in the
/// Communities box).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Entry {
    MyProfile,
    MyStories,
    EmojiStatus,
    NewGroup,
    NewChannel,
    Contacts,
    Calls,
    Communities,
    MyGroups,
    MyChannels,
    Downloads,
    Archive,
    ArchiveToList,
    MarkRead,
    Accounts,
    Settings,
}

/// The menu's groups, a line between two of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// The account: its profile, stories, status and the other accounts.
    You,
    /// Lists to open beside the chats.
    Lists,
    /// Groups and channels, new and yours.
    Create,
    /// The app itself.
    App,
}

impl Entry {
    pub fn group(self) -> Group {
        match self {
            Self::MyProfile | Self::MyStories | Self::EmojiStatus | Self::Accounts => Group::You,
            Self::Contacts | Self::Calls | Self::Archive | Self::ArchiveToList => Group::Lists,
            Self::NewGroup
            | Self::NewChannel
            | Self::Communities
            | Self::MyGroups
            | Self::MyChannels => Group::Create,
            Self::Downloads | Self::MarkRead | Self::Settings => Group::App,
        }
    }
}

/// What the menu says about the archive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveInMenu {
    /// No archived chats: nothing to open.
    Absent,
    /// The archive also has its row on top of the chat list.
    AlsoInList,
    /// Only here (tdesktop `archiveInMainMenu`): with the way back.
    OnlyHere,
}

impl ArchiveInMenu {
    pub fn of(has_archived: bool, in_main_menu: bool) -> Self {
        match (has_archived, in_main_menu) {
            (false, _) => Self::Absent,
            (true, false) => Self::AlsoInList,
            (true, true) => Self::OnlyHere,
        }
    }
}

/// The menu's rows, group by group.
pub fn entries(archive: ArchiveInMenu) -> Vec<Entry> {
    use Entry::*;
    [
        MyProfile,
        MyStories,
        EmojiStatus,
        Accounts,
        Contacts,
        Calls,
        Archive,
        ArchiveToList,
        NewGroup,
        NewChannel,
        MyGroups,
        MyChannels,
        Communities,
        Downloads,
        MarkRead,
        Settings,
    ]
    .into_iter()
    .filter(|e| match e {
        Archive => archive != ArchiveInMenu::Absent,
        ArchiveToList => archive == ArchiveInMenu::OnlyHere,
        _ => true,
    })
    .collect()
}

/// Whether a row's label matches the filter field: every word of the
/// query starts a word of the label, ignoring case ("my ch" finds
/// "My Channels", "read" finds "Mark all chats as read").
pub fn matches_filter(label: &str, query: &str) -> bool {
    let words: Vec<String> = label.split_whitespace().map(str::to_lowercase).collect();
    query
        .split_whitespace()
        .map(str::to_lowercase)
        .all(|q| words.iter().any(|w| w.starts_with(&q)))
}

/// A move of the keyboard highlight in the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Up,
    Down,
}

/// The highlighted row after `step` in a list of `len`, around its ends.
/// `None` (nothing highlighted yet) lands on the first row.
pub fn step(current: Option<usize>, step: Step, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let Some(i) = current.filter(|i| *i < len) else {
        return Some(0);
    };
    Some(match step {
        Step::Up => (i + len - 1) % len,
        Step::Down => (i + 1) % len,
    })
}

/// What the Night Mode switch sets when it is flipped: the opposite of
/// the theme in effect, with the schedule turned off so the choice sticks
/// (tdesktop `ToggleNightMode` keeps the chosen palette the same way).
pub fn night_mode_toggle(dark_now: bool) -> (ThemeChoice, AutoNight) {
    (
        if dark_now {
            ThemeChoice::Light
        } else {
            ThemeChoice::Dark
        },
        AutoNight::Off,
    )
}

/// Whether the switch shows as on: a dark theme is in effect, whether it
/// was chosen or came from the schedule.
pub fn night_mode_on(applied_dark: Option<bool>, choice: ThemeChoice) -> bool {
    applied_dark.unwrap_or(matches!(
        choice,
        ThemeChoice::Dark | ThemeChoice::HighContrast
    ))
}

/// The label of the emoji status entry: tdesktop shows "Set Emoji Status"
/// until the account has a status, then "Change Emoji Status"
/// (`lng_menu_set_status` / `lng_menu_change_status`).
pub fn emoji_status_label(has_status: bool) -> &'static str {
    crate::lang::tr(if has_status {
        crate::lang::keys::MENU_CHANGE_STATUS
    } else {
        crate::lang::keys::MENU_SET_STATUS
    })
}

/// `emojiStatus.expiration_date` for a status set `duration_secs` from
/// `now_secs`: `0` for no expiry, `None` when the date does not fit the
/// 32-bit TDLib field.
pub fn emoji_status_expiration(now_secs: u64, duration_secs: i32) -> Option<i32> {
    if duration_secs <= 0 {
        return Some(0);
    }
    i32::try_from(now_secs.checked_add(duration_secs as u64)?).ok()
}

/// Whether a chat belongs in the menu's "My Groups" (`channels` false) or
/// "My Channels" (`channels` true) list: ones the account created
/// (tdesktop `AddMyChannelsBox`). Only chats whose own membership is
/// known qualify.
pub fn is_my_created_chat(chat: &crate::state::ChatSummary, channels: bool) -> bool {
    use crate::telegram::envelope::{ChannelMemberStatus, ChatKind};
    if chat.member_status() != Some(ChannelMemberStatus::Creator) {
        return false;
    }
    match chat.kind {
        ChatKind::Supergroup { is_channel, .. } => is_channel == channels,
        ChatKind::BasicGroup { .. } => !channels,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_archive_is_in_the_menu_while_there_is_one() {
        let rows = |has, only| entries(ArchiveInMenu::of(has, only));
        assert!(!rows(false, true).contains(&Entry::Archive));
        assert!(rows(true, false).contains(&Entry::Archive));
        // Back to the list only while the list has no row for it.
        assert!(!rows(true, false).contains(&Entry::ArchiveToList));
        assert!(rows(true, true).contains(&Entry::ArchiveToList));
    }

    #[test]
    fn every_group_is_one_run_of_rows() {
        let mut groups: Vec<Group> = entries(ArchiveInMenu::OnlyHere)
            .into_iter()
            .map(Entry::group)
            .collect();
        groups.dedup();
        assert_eq!(
            groups,
            [Group::You, Group::Lists, Group::Create, Group::App]
        );
    }

    #[test]
    fn filter_matches_word_starts() {
        assert!(matches_filter("My Channels", ""));
        assert!(matches_filter("My Channels", "my ch"));
        assert!(matches_filter("Mark all chats as read", "READ"));
        assert!(!matches_filter("My Channels", "annels"));
        assert!(!matches_filter("Settings", "night"));
    }

    #[test]
    fn step_moves_through_the_list_and_around_its_ends() {
        assert_eq!(step(None, Step::Down, 5), Some(0));
        assert_eq!(step(Some(1), Step::Down, 5), Some(2));
        assert_eq!(step(Some(4), Step::Down, 5), Some(0));
        assert_eq!(step(Some(4), Step::Up, 5), Some(3));
        assert_eq!(step(Some(0), Step::Up, 5), Some(4));
        assert_eq!(step(Some(9), Step::Up, 5), Some(0), "a filtered list");
        assert_eq!(step(Some(0), Step::Down, 0), None);
    }

    #[test]
    fn status_label_follows_the_current_status() {
        assert_eq!(emoji_status_label(false), "Set Emoji Status");
        assert_eq!(emoji_status_label(true), "Change Emoji Status");
    }

    #[test]
    fn expiration_adds_the_duration_or_none() {
        assert_eq!(emoji_status_expiration(1_000, 0), Some(0));
        assert_eq!(emoji_status_expiration(1_000, 3_600), Some(4_600));
        assert_eq!(emoji_status_expiration(i32::MAX as u64, 60), None);
    }

    #[test]
    fn toggle_flips_and_pins_the_theme() {
        assert_eq!(
            night_mode_toggle(false),
            (ThemeChoice::Dark, AutoNight::Off)
        );
        assert_eq!(
            night_mode_toggle(true),
            (ThemeChoice::Light, AutoNight::Off)
        );
    }

    #[test]
    fn applied_theme_wins_over_the_stored_choice() {
        assert!(night_mode_on(Some(true), ThemeChoice::Light));
        assert!(!night_mode_on(Some(false), ThemeChoice::Dark));
        assert!(night_mode_on(None, ThemeChoice::HighContrast));
        assert!(!night_mode_on(None, ThemeChoice::Light));
    }
}

#[cfg(test)]
mod created_chat_tests {
    use super::is_my_created_chat;
    use crate::ids::ChatId;
    use crate::state::placeholder_chat;
    use crate::telegram::envelope::{ChannelMemberStatus, ChatKind};

    #[test]
    fn only_created_groups_and_channels_are_listed() {
        let mut chat = placeholder_chat(ChatId(1));
        chat.kind = ChatKind::Supergroup {
            supergroup_id: 1,
            is_channel: true,
        };
        assert!(!is_my_created_chat(&chat, true), "membership unknown");
        chat.assume_member_status(Some(ChannelMemberStatus::Administrator));
        assert!(!is_my_created_chat(&chat, true));
        chat.assume_member_status(Some(ChannelMemberStatus::Creator));
        assert!(is_my_created_chat(&chat, true));
        assert!(!is_my_created_chat(&chat, false));
        chat.kind = ChatKind::BasicGroup { basic_group_id: 2 };
        assert!(is_my_created_chat(&chat, false));
        chat.kind = ChatKind::Private {
            user_id: crate::ids::UserId(3),
        };
        assert!(!is_my_created_chat(&chat, false));
    }
}
