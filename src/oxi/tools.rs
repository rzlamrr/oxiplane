//! The switches of the message tools (details, Repeat Message, copying out
//! of protected chats, message shots), persisted in `oxi_message_tools.json`
//! with a process-wide copy, as [`super::prefs`] does.
use crate::settings::{AccountPaths, load_json_prefs, save_json_prefs};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};

const FILE: &str = "oxi_message_tools.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolPrefs {
    /// "Details" in the message menu.
    pub details: bool,
    /// "Repeat Message" in the message menu.
    pub repeat: bool,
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
            details: true,
            repeat: true,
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
    const fn from_bits(bits: u32) -> Self {
        Self {
            details: bits & 1 != 0,
            repeat: bits & (1 << 1) != 0,
            copy_protected: bits & (1 << 2) != 0,
            shot: bits & (1 << 3) != 0,
            shot_background: bits & (1 << 4) != 0,
            shot_date: bits & (1 << 5) != 0,
            shot_reactions: bits & (1 << 6) != 0,
            shot_header: bits & (1 << 7) != 0,
            shot_spoilers: bits & (1 << 8) != 0,
        }
    }

    fn bits(self) -> u32 {
        [
            self.details,
            self.repeat,
            self.copy_protected,
            self.shot,
            self.shot_background,
            self.shot_date,
            self.shot_reactions,
            self.shot_header,
            self.shot_spoilers,
        ]
        .into_iter()
        .enumerate()
        .fold(0, |bits, (at, on)| bits | (u32::from(on) << at))
    }
}

/// Off until the app installs the saved set (as [`super::prefs`]).
static CURRENT: AtomicU32 = AtomicU32::new(0);

thread_local! {
    /// This thread's own copy, once it is isolated.
    static LOCAL: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

/// Keep the switches for the calling thread alone from now on, all off.
#[doc(hidden)]
pub fn isolate_for_tests() {
    let _ = LOCAL.try_with(|local| local.set(Some(0)));
}

/// The switches now.
pub fn prefs() -> ToolPrefs {
    let local = LOCAL.try_with(std::cell::Cell::get).ok().flatten();
    ToolPrefs::from_bits(local.unwrap_or_else(|| CURRENT.load(Ordering::Relaxed)))
}

/// Replace the switches for this process; [`save`] persists them.
pub fn set_prefs(prefs: ToolPrefs) {
    let isolated = LOCAL
        .try_with(|local| {
            let isolated = local.get().is_some();
            if isolated {
                local.set(Some(prefs.bits()));
            }
            isolated
        })
        .unwrap_or(false);
    if !isolated {
        CURRENT.store(prefs.bits(), Ordering::Relaxed);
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
    fn every_switch_survives_its_bit_and_its_file() {
        let prefs = ToolPrefs::default();
        assert_eq!(ToolPrefs::from_bits(prefs.bits()), prefs);
        for bit in 0..9 {
            assert_eq!(ToolPrefs::from_bits(1 << bit).bits(), 1 << bit);
        }
        let dir = crate::scratch::unique_dir("quill-oxi-tools");
        let paths = AccountPaths::for_root(&dir, &crate::ids::AccountKey::primary());
        let odd = ToolPrefs::from_bits(0b1_0101_0101);
        save(&paths, &odd);
        assert_eq!(load(&paths), odd);
    }

    #[test]
    fn an_isolated_thread_keeps_its_own_switches() {
        isolate_for_tests();
        assert_eq!(prefs(), ToolPrefs::from_bits(0));
        set_prefs(ToolPrefs::default());
        assert_eq!(prefs(), ToolPrefs::default());
        assert_eq!(CURRENT.load(Ordering::Relaxed), 0);
    }
}
