//! When one client's kept messages are read from disk and written again
//! (`crate::oxi::kept_store` is the file).
use super::types::OwnerClaim;
use super::*;
use crate::clock::Instant;
use crate::oxi::kept::Saved;
use crate::oxi::kept_store::KeptFile;
use crate::telegram::envelope::AuthorizationState;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

/// A change waits this long for the ones that come with it: a cleared chat
/// deletes its messages in many updates.
const SAVE_AFTER: Duration = Duration::from_secs(2);

/// Where this client is with its file.
#[derive(Default)]
pub(crate) enum KeptStore {
    /// Not read yet, or saving is off: nothing is written.
    #[default]
    Unread,
    /// A worker reads and opens it.
    Reading(Receiver<std::io::Result<Saved>>),
    /// The session holds what the file does, and what changed since.
    Open {
        /// `OxiState::changes` as last written; `None`: must be written.
        written: Option<u64>,
        /// When the first change not written yet was seen.
        changed_at: Option<Instant>,
    },
    /// The file is there and could not be read: this run leaves it alone.
    Unreadable,
}

impl<S: JsonSender> ConnectDriver<S> {
    fn kept_file(&self) -> KeptFile {
        KeptFile::new(&self.paths, &self.database_key)
    }

    /// The folder was checked for the user signed in now, so what is in it
    /// is theirs (`claim_account_owner`).
    fn folder_is_mine(&self) -> bool {
        let owner = match self.owner_claim {
            OwnerClaim::Saved(user) | OwnerClaim::Unsaved { user, .. } => user,
            OwnerClaim::Unclaimed => return false,
        };
        self.session.my_user_id == Some(owner)
    }

    /// Read the file once, then write it a moment after a change. True when
    /// messages came back.
    pub(crate) fn kept_store_tick(&mut self, now: Instant) -> bool {
        if !crate::oxi::shared_prefs().save_kept
            || !matches!(self.session.auth, AuthorizationState::Ready)
        {
            self.kept_store = KeptStore::Unread;
            return false;
        }
        if !self.chats_path_active() || !self.folder_is_mine() {
            return false;
        }
        let changes = self.session.oxi.changes();
        match &mut self.kept_store {
            KeptStore::Unread => {
                if let Some(answer) = read(self.kept_file()) {
                    self.kept_store = KeptStore::Reading(answer);
                }
                false
            }
            KeptStore::Reading(answer) => match answer.try_recv() {
                Ok(Ok(saved)) => {
                    self.session.restore_saved(saved);
                    self.kept_store = KeptStore::Open {
                        // What this run kept before the file was read is not
                        // in it.
                        written: (changes == 0).then_some(changes),
                        changed_at: None,
                    };
                    true
                }
                Err(TryRecvError::Empty) => false,
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                    self.kept_store = KeptStore::Unreadable;
                    false
                }
            },
            KeptStore::Open {
                written,
                changed_at,
            } => {
                if *written == Some(changes) {
                    *changed_at = None;
                } else if now.saturating_duration_since(*changed_at.get_or_insert(now))
                    >= SAVE_AFTER
                {
                    self.save_kept_now();
                }
                false
            }
            KeptStore::Unreadable => false,
        }
    }

    /// Write what changed at once: the client is about to close.
    pub(crate) fn save_kept_now(&mut self) {
        let changes = self.session.oxi.changes();
        if matches!(self.kept_store, KeptStore::Open { written, .. } if written != Some(changes)) {
            self.kept_file().write(&self.session.oxi);
            self.kept_store = KeptStore::Open {
                written: Some(changes),
                changed_at: None,
            };
        }
    }

    /// The user deletes every copy this account keeps, saved or not.
    pub fn forget_all_kept(&mut self) {
        self.session.forget_all_kept();
        self.kept_file().remove();
        if !matches!(self.kept_store, KeptStore::Unread) {
            self.kept_store = KeptStore::Open {
                written: Some(self.session.oxi.changes()),
                changed_at: None,
            };
        }
    }
}

/// Read and open `file` off the UI thread. `None`: no thread could start.
#[cfg(not(test))]
fn read(file: KeptFile) -> Option<Receiver<std::io::Result<Saved>>> {
    let (answer, answered) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("oxi-kept-read".into())
        .spawn(move || {
            let _ = answer.send(file.read());
            crate::wake::UPDATES.poke();
        })
        .ok()?;
    Some(answered)
}

/// Tests read in place, so the next tick has the answer.
#[cfg(test)]
fn read(file: KeptFile) -> Option<Receiver<std::io::Result<Saved>>> {
    let (answer, answered) = std::sync::mpsc::channel();
    let _ = answer.send(file.read());
    Some(answered)
}
