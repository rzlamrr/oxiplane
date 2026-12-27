//! The Oxi switches, persisted in `oxi_prefs.json` and read from
//! anywhere through a process-wide copy (as `power_saving` does).
use crate::ids::AccountKey;
use crate::settings::{AccountPaths, load_json_prefs, save_json_prefs};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};

const FILE: &str = "oxi_prefs.json";

/// The switches as they are saved. A missing file reads as AyuGram's own
/// defaults: deleted and edited messages are kept, ghost mode is off and,
/// once turned on, hides everything it can.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OxiPrefs {
    /// Ghost mode. The `hide_*` choices apply only while it is on.
    pub ghost: bool,
    pub hide_read: bool,
    pub hide_story_views: bool,
    pub hide_online: bool,
    pub hide_typing: bool,
    /// With read receipts hidden, sending a message to a chat reads it.
    pub read_after_reply: bool,
    pub keep_deleted: bool,
    pub keep_edits: bool,
    /// Keep messages deleted in chats with bots too. Bots often delete their
    /// own messages to tidy up.
    pub keep_from_bots: bool,
    /// Save what is kept, encrypted, so it is there after a restart.
    pub save_kept: bool,
    /// Keep Oxiplane's windows out of screen capture.
    pub streamer: bool,
}

impl Default for OxiPrefs {
    fn default() -> Self {
        Self {
            ghost: false,
            hide_read: true,
            hide_story_views: true,
            hide_online: true,
            hide_typing: true,
            read_after_reply: true,
            keep_deleted: true,
            keep_edits: true,
            keep_from_bots: false,
            save_kept: true,
            streamer: false,
        }
    }
}

/// What ghost mode can hold back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hide {
    /// Read receipts, and "listened" on voice and video messages.
    Read,
    StoryViews,
    Online,
    /// Typing, recording and watching-an-emoji statuses.
    Typing,
}

impl OxiPrefs {
    /// Nothing on: how Oxiplane behaves without these features.
    pub const OFF: Self = Self::from_bits(0);

    pub const fn hides(&self, what: Hide) -> bool {
        self.ghost
            && match what {
                Hide::Read => self.hide_read,
                Hide::StoryViews => self.hide_story_views,
                Hide::Online => self.hide_online,
                Hide::Typing => self.hide_typing,
            }
    }

    const fn from_bits(bits: u32) -> Self {
        Self {
            ghost: bits & 1 != 0,
            hide_read: bits & (1 << 1) != 0,
            hide_story_views: bits & (1 << 2) != 0,
            hide_online: bits & (1 << 3) != 0,
            hide_typing: bits & (1 << 4) != 0,
            read_after_reply: bits & (1 << 5) != 0,
            keep_deleted: bits & (1 << 6) != 0,
            keep_edits: bits & (1 << 7) != 0,
            streamer: bits & (1 << 8) != 0,
            save_kept: bits & (1 << 9) != 0,
            keep_from_bots: bits & (1 << 10) != 0,
        }
    }

    fn bits(self) -> u32 {
        [
            self.ghost,
            self.hide_read,
            self.hide_story_views,
            self.hide_online,
            self.hide_typing,
            self.read_after_reply,
            self.keep_deleted,
            self.keep_edits,
            self.streamer,
            self.save_kept,
            self.keep_from_bots,
        ]
        .into_iter()
        .enumerate()
        .fold(0, |bits, (at, on)| bits | (u32::from(on) << at))
    }
}

/// Off until the app installs the saved set, so a session built without the
/// app (tests, the headless connect check) behaves as plain Oxiplane.
static CURRENT: AtomicU32 = AtomicU32::new(0);

thread_local! {
    /// This thread's own copy, once it is isolated.
    static LOCAL: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

/// Keep the switches for the calling thread alone from now on, all off:
/// tests run in parallel on threads of their own.
#[doc(hidden)]
pub fn isolate_for_tests() {
    let _ = LOCAL.try_with(|local| local.set(Some(0)));
}

/// The switches every account shares. Ghost mode can be each account's own:
/// ask [`prefs`] or [`hides`] about it, never this.
pub fn shared_prefs() -> OxiPrefs {
    let local = LOCAL.try_with(std::cell::Cell::get).ok().flatten();
    OxiPrefs::from_bits(local.unwrap_or_else(|| CURRENT.load(Ordering::Relaxed)))
}

/// Replace the shared switches for this process; [`save`] persists them.
/// What the user changes goes through [`super::ghost::set_prefs_of`].
pub fn set_shared_prefs(prefs: OxiPrefs) {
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

/// The switches as `account` has them now.
pub fn prefs(account: &AccountKey) -> OxiPrefs {
    super::ghost::prefs_of(account)
}

/// Whether `account`'s ghost mode holds `what` back right now.
pub fn hides(account: &AccountKey, what: Hide) -> bool {
    prefs(account).hides(what)
}

/// The saved switches; a missing or corrupt file reads as the defaults.
pub fn load(paths: &AccountPaths) -> OxiPrefs {
    load_json_prefs(paths, FILE)
}

pub fn save(paths: &AccountPaths, prefs: &OxiPrefs) {
    save_json_prefs(paths, FILE, prefs);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_switch_survives_the_process_wide_copy() {
        for bit in 0..11 {
            let prefs = OxiPrefs::from_bits(1 << bit);
            assert_eq!(prefs.bits(), 1 << bit);
            assert_ne!(prefs, OxiPrefs::OFF, "bit {bit} names a switch");
        }
        let defaults = OxiPrefs::default();
        assert_eq!(OxiPrefs::from_bits(defaults.bits()), defaults);
    }

    /// The core reads nothing from the streamer switch, so the tests beside
    /// this one don't notice it.
    #[test]
    fn a_change_reaches_every_thread() {
        let before = shared_prefs();
        set_shared_prefs(OxiPrefs {
            streamer: true,
            ..before
        });
        let seen = std::thread::spawn(shared_prefs).join();
        set_shared_prefs(before);
        assert!(seen.is_ok_and(|seen| seen.streamer));
        assert_eq!(shared_prefs(), before);
    }

    #[test]
    fn ghost_mode_is_the_master_switch() {
        let mut prefs = OxiPrefs::default();
        assert!(!prefs.hides(Hide::Read), "off by default");
        prefs.ghost = true;
        for what in [Hide::Read, Hide::StoryViews, Hide::Online, Hide::Typing] {
            assert!(prefs.hides(what), "{what:?}");
        }
        prefs.hide_typing = false;
        assert!(!prefs.hides(Hide::Typing));
        assert!(prefs.hides(Hide::Read), "the others stay");
    }

    #[test]
    fn an_older_file_fills_in_the_defaults() {
        let prefs: OxiPrefs = serde_json::from_str(r#"{"ghost":true}"#).unwrap();
        assert_eq!(
            prefs,
            OxiPrefs {
                ghost: true,
                ..OxiPrefs::default()
            }
        );
    }
}
