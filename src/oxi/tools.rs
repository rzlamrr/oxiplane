//! The switches of the message tools (the menu's own entries, copying out of
//! protected chats, message shots), persisted in `oxi_message_tools.json`
//! with a process-wide copy, as [`super::prefs`] does.
use super::look::MenuVisibility;
use crate::settings::{AccountPaths, load_json_prefs, save_json_prefs};
use serde::{Deserialize, Deserializer, Serialize};
use std::cell::Cell;
use std::sync::RwLock;

const FILE: &str = "oxi_message_tools.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolPrefs {
    /// "Details" in the message menu.
    #[serde(deserialize_with = "choice_or_switch")]
    pub details: MenuVisibility,
    /// "Repeat Message" in the message menu.
    #[serde(deserialize_with = "choice_or_switch")]
    pub repeat: MenuVisibility,
    /// "Filter Messages Like This" and "Hide Sender's Messages", while
    /// filters are on.
    pub add_filter: MenuVisibility,
    /// "User Messages" in a group.
    pub user_messages: MenuVisibility,
    /// "Hide Message".
    pub hide: MenuVisibility,
    /// Forward from chats that restrict it, as new messages.
    pub copy_protected: bool,
    /// "Screenshot" among a selection's buttons.
    pub shot: bool,
    /// What a message shot shows; changed in its box.
    pub shot_background: bool,
    pub shot_date: bool,
    pub shot_reactions: bool,
    pub shot_header: bool,
    pub shot_spoilers: bool,
}

impl Default for ToolPrefs {
    fn default() -> Self {
        Self {
            details: MenuVisibility::WithModifier,
            repeat: MenuVisibility::Hidden,
            add_filter: MenuVisibility::Visible,
            user_messages: MenuVisibility::WithModifier,
            hide: MenuVisibility::Hidden,
            copy_protected: true,
            shot: true,
            shot_background: true,
            shot_date: false,
            shot_reactions: false,
            shot_header: true,
            shot_spoilers: true,
        }
    }
}

impl ToolPrefs {
    /// Everything off: what is in force until the app installs the saved
    /// set.
    const OFF: Self = Self {
        details: MenuVisibility::Hidden,
        repeat: MenuVisibility::Hidden,
        add_filter: MenuVisibility::Hidden,
        user_messages: MenuVisibility::Hidden,
        hide: MenuVisibility::Hidden,
        copy_protected: false,
        shot: false,
        shot_background: false,
        shot_date: false,
        shot_reactions: false,
        shot_header: false,
        shot_spoilers: false,
    };
}

/// A menu entry's choice, or the switch it was before there was one.
fn choice_or_switch<'de, D: Deserializer<'de>>(from: D) -> Result<MenuVisibility, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Switch(bool),
        Choice(MenuVisibility),
    }
    Ok(match Saved::deserialize(from)? {
        Saved::Switch(true) => MenuVisibility::Visible,
        Saved::Switch(false) => MenuVisibility::Hidden,
        Saved::Choice(choice) => choice,
    })
}

/// Off until the app installs the saved set (as [`super::prefs`]).
static CURRENT: RwLock<ToolPrefs> = RwLock::new(ToolPrefs::OFF);

thread_local! {
    /// This thread's own copy, once it is isolated.
    static LOCAL: Cell<Option<ToolPrefs>> = const { Cell::new(None) };
}

/// Keep the switches for the calling thread alone from now on, all off.
#[doc(hidden)]
pub fn isolate_for_tests() {
    let _ = LOCAL.try_with(|local| local.set(Some(ToolPrefs::OFF)));
}

/// The switches now.
pub fn prefs() -> ToolPrefs {
    let local = LOCAL.try_with(Cell::get).ok().flatten();
    local.unwrap_or_else(|| *crate::locks::read_or_recover(&CURRENT))
}

/// Replace the switches for this process; [`save`] persists them.
pub fn set_prefs(prefs: ToolPrefs) {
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

/// The saved switches; a missing or corrupt file reads as the defaults.
pub fn load(paths: &AccountPaths) -> ToolPrefs {
    load_json_prefs(paths, FILE)
}

pub fn save(paths: &AccountPaths, prefs: &ToolPrefs) {
    save_json_prefs(paths, FILE, prefs);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switches_survive_their_file() {
        let dir = crate::scratch::unique_dir("oxi-oxi-tools");
        let paths = AccountPaths::for_root(&dir, &crate::ids::AccountKey::primary());
        let odd = ToolPrefs {
            hide: MenuVisibility::WithModifier,
            shot: true,
            ..ToolPrefs::OFF
        };
        save(&paths, &odd);
        assert_eq!(load(&paths), odd);
    }

    #[test]
    fn a_switch_saved_before_the_choice_keeps_its_answer() {
        let saved: ToolPrefs =
            serde_json::from_str(r#"{"details":true,"repeat":false,"shot":false}"#).unwrap();
        assert_eq!(saved.details, MenuVisibility::Visible);
        assert_eq!(saved.repeat, MenuVisibility::Hidden);
        assert!(!saved.shot);
        assert_eq!(saved.add_filter, ToolPrefs::default().add_filter);
    }

    #[test]
    fn an_isolated_thread_keeps_its_own_switches() {
        isolate_for_tests();
        assert_eq!(prefs(), ToolPrefs::OFF);
        set_prefs(ToolPrefs::default());
        assert_eq!(prefs(), ToolPrefs::default());
        assert_eq!(*crate::locks::read_or_recover(&CURRENT), ToolPrefs::OFF);
    }
}
