//! Reading a whole folder: whether it has anything unread, and "Mark as
//! read" for it (tdesktop `MarkAsReadMenu`, `readChatList`).
#![deny(clippy::indexing_slicing)]

use super::app::QuillApp;
use super::status_note::StatusNote;
use super::user_error::user_error_for;
use gpui_kit::Context;
use quill::lang::keys;

impl QuillApp {
    /// Whether any chat of the folder (or any chat at all for `None`) is
    /// unread: the menu shows "Mark as read" only then (tdesktop
    /// `MarkAsReadMenu::AddChatListAction`).
    pub(super) fn folder_has_unread(&self, folder_id: Option<i32>) -> bool {
        self.session().is_some_and(|s| {
            s.chats.values().any(|c| {
                c.is_unread()
                    && match folder_id {
                        Some(id) => c.folder_positions.contains_key(&id),
                        None => c.in_main_list(),
                    }
            })
        })
    }

    /// "Mark as read" for one folder (`readChatList`), or the main list.
    pub(super) fn mark_folder_read(&mut self, folder_id: Option<i32>, cx: &mut Context<Self>) {
        let Some(folder_id) = folder_id else {
            self.mark_all_chats_as_read(false, cx);
            return;
        };
        if let Some(live) = self.live.as_mut() {
            if let Err(err) = live.driver.mark_folder_as_read(folder_id) {
                self.set_note(StatusNote::error(user_error_for(
                    keys::Q_NOTES_FAILED_FOLDER_READ,
                    &err,
                )));
            }
        } else if let Some(session) = self.demo_session.as_mut() {
            session.mark_chats_read_locally(|chat| chat.folder_positions.contains_key(&folder_id));
        }
        cx.notify();
    }
}
