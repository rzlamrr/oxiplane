//! Whose ghost mode it is: one set of choices for every account, or one for
//! each ("Separate for each account"). Saved in `oxi_ghost.json` with a
//! process-wide copy, as [`super::prefs`] does; the shared choices stay in
//! `oxi_prefs.json`.
#![deny(clippy::indexing_slicing)]

use super::prefs::{OxiPrefs, set_shared_prefs, shared_prefs};
use crate::ids::AccountKey;
use crate::settings::{AccountPaths, app_prefs_paths, load_json_prefs, save_json_prefs};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::RwLock;

const FILE: &str = "oxi_ghost.json";

/// The part of [`OxiPrefs`] an account can have for itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GhostChoices {
    ghost: bool,
    hide_read: bool,
    hide_story_views: bool,
    hide_online: bool,
    hide_typing: bool,
    read_after_reply: bool,
}

impl Default for GhostChoices {
    fn default() -> Self {
        Self::of(&OxiPrefs::default())
    }
}

impl GhostChoices {
    fn of(prefs: &OxiPrefs) -> Self {
        Self {
            ghost: prefs.ghost,
            hide_read: prefs.hide_read,
            hide_story_views: prefs.hide_story_views,
            hide_online: prefs.hide_online,
            hide_typing: prefs.hide_typing,
            read_after_reply: prefs.read_after_reply,
        }
    }

    /// `prefs` with these choices in place of its own.
    fn over(self, prefs: OxiPrefs) -> OxiPrefs {
        OxiPrefs {
            ghost: self.ghost,
            hide_read: self.hide_read,
            hide_story_views: self.hide_story_views,
            hide_online: self.hide_online,
            hide_typing: self.hide_typing,
            read_after_reply: self.read_after_reply,
            ..prefs
        }
    }
}

/// Whose the choices are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GhostScope {
    /// One set for every account: the one in [`OxiPrefs`].
    #[default]
    Shared,
    /// Each account has its own. One that is not here yet, because nothing
    /// was changed on it, goes by the shared set.
    PerAccount(HashMap<AccountKey, GhostChoices>),
}

impl GhostScope {
    fn own(&self, account: &AccountKey) -> Option<GhostChoices> {
        match self {
            Self::Shared => None,
            Self::PerAccount(accounts) => accounts.get(account).copied(),
        }
    }
}

/// Shared until the app installs the saved scope (as [`super::prefs`]).
static CURRENT: RwLock<GhostScope> = RwLock::new(GhostScope::Shared);

thread_local! {
    /// This thread's own copy, once it is isolated.
    static LOCAL: RefCell<Option<GhostScope>> = const { RefCell::new(None) };
}

/// Keep the scope for the calling thread alone from now on, shared.
#[doc(hidden)]
pub fn isolate_for_tests() {
    let _ = LOCAL.try_with(|local| local.replace(Some(GhostScope::Shared)));
}

fn read<T>(f: impl Fn(&GhostScope) -> T) -> T {
    let local = LOCAL.try_with(|local| {
        let scope = local.try_borrow().ok()?;
        scope.as_ref().map(&f)
    });
    match local.ok().flatten() {
        Some(seen) => seen,
        None => f(&crate::locks::read_or_recover(&CURRENT)),
    }
}

/// Replace the scope for this process; [`save`] persists it.
pub fn set(scope: GhostScope) {
    let isolated = LOCAL
        .try_with(|local| local.try_borrow().is_ok_and(|local| local.is_some()))
        .unwrap_or(false);
    if isolated {
        let _ = LOCAL.try_with(|local| local.replace(Some(scope)));
    } else {
        *crate::locks::write_or_recover(&CURRENT) = scope;
    }
}

/// The scope now.
pub fn current() -> GhostScope {
    read(GhostScope::clone)
}

/// Whether each account has choices of its own.
pub fn is_per_account() -> bool {
    read(|scope| matches!(scope, GhostScope::PerAccount(_)))
}

/// The switches as `account` has them.
pub fn prefs_of(account: &AccountKey) -> OxiPrefs {
    // Its own choices first: `share_from` changes the shared set before it
    // drops them, so a reader on another thread sees one or the other.
    let own = read(|scope| scope.own(account));
    let shared = shared_prefs();
    own.map_or(shared, |own| own.over(shared))
}

/// Make `prefs` what `account` has. Its ghost choices stay with it while
/// they are per account; everything else is for every account.
pub fn set_prefs_of(account: &AccountKey, prefs: OxiPrefs) {
    let GhostScope::PerAccount(mut accounts) = current() else {
        set_shared_prefs(prefs);
        return;
    };
    let choices = GhostChoices::of(&prefs);
    if choices != GhostChoices::of(&prefs_of(account)) {
        accounts.insert(account.clone(), choices);
        set(GhostScope::PerAccount(accounts));
    }
    set_shared_prefs(GhostChoices::of(&shared_prefs()).over(prefs));
}

/// Give each account its own choices, all starting from the shared ones.
pub fn separate() {
    if !is_per_account() {
        set(GhostScope::PerAccount(HashMap::new()));
    }
}

/// Back to one set for every account: the one `account` has.
pub fn share_from(account: &AccountKey) {
    set_shared_prefs(prefs_of(account));
    set(GhostScope::Shared);
}

/// `account` logged out or was removed: its choices go, since its key is
/// given out again.
pub(crate) fn forget_account(app_root: &Path, account: &AccountKey) {
    let GhostScope::PerAccount(mut accounts) = current() else {
        return;
    };
    if accounts.remove(account).is_some() {
        let scope = GhostScope::PerAccount(accounts);
        save(&app_prefs_paths(app_root), &scope);
        set(scope);
    }
}

/// The saved scope; a missing or corrupt file reads as shared.
pub fn load(paths: &AccountPaths) -> GhostScope {
    load_json_prefs(paths, FILE)
}

pub fn save(paths: &AccountPaths, scope: &GhostScope) {
    save_json_prefs(paths, FILE, scope);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oxi::prefs::isolate_for_tests as isolate_prefs;

    fn accounts() -> (AccountKey, AccountKey) {
        isolate_prefs();
        isolate_for_tests();
        set_shared_prefs(OxiPrefs::default());
        (AccountKey::primary(), AccountKey("account-2".into()))
    }

    fn turn_on(account: &AccountKey) {
        let prefs = prefs_of(account);
        set_prefs_of(
            account,
            OxiPrefs {
                ghost: true,
                ..prefs
            },
        );
    }

    #[test]
    fn shared_choices_are_everyones() {
        let (one, two) = accounts();
        turn_on(&one);
        assert!(prefs_of(&one).ghost && prefs_of(&two).ghost);
    }

    #[test]
    fn separate_choices_stay_with_their_account() {
        let (one, two) = accounts();
        separate();
        turn_on(&one);
        assert!(prefs_of(&one).ghost);
        assert!(!prefs_of(&two).ghost && !shared_prefs().ghost);
    }

    #[test]
    fn separating_changes_nothing_until_a_choice_is_made() {
        let (one, two) = accounts();
        turn_on(&one);
        separate();
        assert!(prefs_of(&one).ghost && prefs_of(&two).ghost);
        let off = OxiPrefs {
            ghost: false,
            ..prefs_of(&two)
        };
        set_prefs_of(&two, off);
        assert!(prefs_of(&one).ghost && !prefs_of(&two).ghost);
        separate();
        assert!(!prefs_of(&two).ghost, "already separate");
    }

    #[test]
    fn the_other_switches_stay_shared() {
        let (one, two) = accounts();
        separate();
        turn_on(&one);
        let streaming = OxiPrefs {
            streamer: true,
            ..prefs_of(&one)
        };
        set_prefs_of(&one, streaming);
        assert!(prefs_of(&two).streamer && !prefs_of(&two).ghost);
        assert!(!shared_prefs().ghost);
    }

    #[test]
    fn sharing_again_keeps_the_choices_of_the_account_on_screen() {
        let (one, two) = accounts();
        separate();
        turn_on(&two);
        share_from(&two);
        assert!(!is_per_account());
        assert!(prefs_of(&one).ghost && prefs_of(&two).ghost);
    }

    #[test]
    fn a_forgotten_account_starts_over_and_the_file_knows() {
        let (one, two) = accounts();
        let root = crate::scratch::unique_dir("oxi-ghost");
        let paths = app_prefs_paths(&root);
        assert_eq!(load(&paths), GhostScope::Shared);
        separate();
        turn_on(&one);
        turn_on(&two);
        save(&paths, &current());
        assert_eq!(load(&paths), current());

        forget_account(&root, &two);
        assert!(prefs_of(&one).ghost && !prefs_of(&two).ghost);
        assert_eq!(load(&paths), current());
    }
}
