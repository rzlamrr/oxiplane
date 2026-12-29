//! The run's first connection, begun in `main` before AppKit and the window
//! start. A worker does what `start_connection` does before a client opens
//! (the startup sweep, the database key from the keychain, the account
//! folders) and loads TDLib; [`open_if_ready`]
//! then opens the client on the main thread, so TDLib reads its database and
//! the chat list while the window is built. Begun from `OxiApp::new`, all
//! of it waited for the window instead.
#![deny(clippy::indexing_slicing)]

use super::background_accounts::deleting::{Sweep, live_secrets};
use super::connect_ui::{Prepared, prepare_startup};
use futures_channel::oneshot;
use oxi::connect::{ConnectBlocker, LiveConnect, start_prepared_live_connect};
use oxi::credentials::TelegramCredentials;
use oxi::diagnostics::DiscardSink;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How far the first connection got before `OxiApp` asked for it.
pub(super) enum First {
    /// The preparation on the worker: `None` when it left the connection to
    /// `start_connection` (a local passcode, or no app folder).
    Preparing(oneshot::Receiver<Option<Prepared>>),
    Opened {
        /// The folders the startup sweep deleted.
        swept: (PathBuf, Vec<oxi::ids::AccountKey>),
        client: Box<Result<LiveConnect, ConnectBlocker>>,
    },
}

thread_local! {
    /// Main thread only: the opened client is bound to it.
    static FIRST: Cell<Option<First>> = const { Cell::new(None) };
}

/// Prepare the active account's connection on a worker thread. Call once,
/// on the main thread, before the application starts.
pub fn begin(credentials: Option<TelegramCredentials>) {
    // An account the last run was still signing in to goes before anything
    // reads the startup account or sweeps folders (#1590): Oxiplane opens on
    // the account it was added from, never on its sign-in.
    if let Some(root) = oxi::settings::safe_app_root() {
        if let Err(err) = oxi::settings::abandon_sign_ins(&root) {
            eprintln!("oxi: could not drop unfinished sign-ins: {err}");
        }
        record_first_run(&root, credentials.is_some());
    }
    let (done, early) = oneshot::channel();
    let spawned = oxi::thread_guard::spawn_guarded("oxi-early-connect", move || {
        let prepared = prepare(credentials);
        oxi::startup_trace::mark("early_prepared");
        let _ = done.send(prepared);
    });
    if spawned.is_ok() {
        FIRST.set(Some(First::Preparing(early)));
    }
}

/// Write down that a fresh install's onboarding started, before the worker
/// lets TDLib make its database: `OxiApp::new` looks later, and would take
/// that database for an install from before the onboarding and skip it.
/// Without credentials there is no sign-in and no onboarding to record.
fn record_first_run(root: &Path, has_credentials: bool) {
    if has_credentials {
        let _ = oxi::settings::first_run_pending(root);
    }
}

/// What `start_connection` does on a worker before the first client opens.
fn prepare(credentials: Option<TelegramCredentials>) -> Option<Prepared> {
    let root = oxi::settings::safe_app_root()?;
    // With a local passcode the database key is wrapped: the connection
    // starts after the first unlock.
    if oxi::passcode::load_config(&root).is_some() {
        return None;
    }
    let secrets = live_secrets();
    let swept = Sweep::pending(root.clone(), secrets.clone()).run();
    let prepared = prepare_startup(credentials, Some(root), secrets().as_ref(), &swept.1);
    if prepared.is_ok() {
        // The client opens on the main thread, over the library loaded here.
        let _ = oxi::telegram::hub::TdHub::shared(Arc::new(DiscardSink));
    }
    Some((Some(swept), prepared))
}

/// Open the first client if its preparation is done; otherwise leave it
/// to `start_connection`. Main thread.
pub fn open_if_ready() {
    // Taken out for the whole call, so opening the client can never meet
    // a held borrow; whatever is still waiting goes back at the end.
    let mut early = match FIRST.take() {
        Some(First::Preparing(early)) => early,
        other => {
            FIRST.set(other);
            return;
        }
    };
    match early.try_recv() {
        Ok(Some(Some((Some(swept), prepared)))) => {
            let client = prepared.and_then(|(credentials, prepared)| {
                start_prepared_live_connect(credentials, prepared, Arc::new(DiscardSink))
            });
            FIRST.set(Some(First::Opened {
                swept,
                client: Box::new(client),
            }));
        }
        // Still preparing.
        Ok(None) => FIRST.set(Some(First::Preparing(early))),
        // Left to `start_connection`, or the worker died: it prepares again.
        Ok(Some(_)) | Err(_) => {}
    }
}

/// The early connection, for the run's first connection only.
pub(super) fn take() -> Option<First> {
    FIRST.take()
}

#[cfg(test)]
mod tests {
    use super::record_first_run;
    use oxi::ids::AccountKey;
    use oxi::settings::{AccountPaths, FirstRun, first_run_pending, first_run_stage};

    fn temp_root(name: &str) -> std::path::PathBuf {
        let root = oxi::scratch::process_dir("oxi-early-connect").join(name);
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    fn make_database(root: &std::path::Path) {
        let paths = AccountPaths::for_root(root, &AccountKey::primary());
        std::fs::create_dir_all(&paths.tdlib_database).expect("database dir");
        std::fs::write(paths.tdlib_database.join("td.binlog"), b"x").expect("binlog");
    }

    /// TDLib's database, made while the window is built, does not hide the
    /// onboarding of a fresh install.
    #[test]
    fn the_early_connection_does_not_skip_a_fresh_installs_onboarding() {
        let root = temp_root("fresh");
        record_first_run(&root, true);
        make_database(&root);
        assert!(first_run_pending(&root));
    }

    #[test]
    fn an_install_from_before_the_onboarding_still_skips_it() {
        let root = temp_root("upgraded");
        make_database(&root);
        record_first_run(&root, true);
        assert!(!first_run_pending(&root));
    }

    #[test]
    fn nothing_is_recorded_without_credentials() {
        let root = temp_root("no-credentials");
        record_first_run(&root, false);
        assert_eq!(first_run_stage(&root), FirstRun::NotStarted);
    }
}
