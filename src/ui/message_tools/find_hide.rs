//! Two of the message menu's entries: the sender's messages in this chat,
//! and leaving a message out of the chat on this computer.
#![deny(clippy::indexing_slicing)]

use super::OxiApp;
use crate::ui::message_menu_ui::{MenuRow, menu_row};
use crate::ui::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::*;
use oxi::ids::{ChatId, MessageId};
use oxi::lang::{keys, tr};
use oxi::message_menu::order;
use oxi::oxi::tools;
use oxi::state::HistoryMessage;
use oxi::telegram::envelope::MessageSender;

/// After Read Up to Here.
const USER_MESSAGES: u8 = order::VIEW_COMMENTS + 2;
/// After Delete, which removes a message for good.
const HIDE_MESSAGE: u8 = order::DELETE + 1;

impl OxiApp {
    /// "User Messages", in a group.
    pub(super) fn user_messages_row(
        &self,
        message: &HistoryMessage,
        extended: bool,
        cx: &mut Context<Self>,
    ) -> Option<MenuRow> {
        let sender = message.sender?;
        let session = self.session()?;
        if !tools::prefs().user_messages.shows(extended)
            || session.open_chat_id() != Some(message.chat_id)
            || !session.chat_search_can_pick_sender()
        {
            return None;
        }
        Some(menu_row(
            USER_MESSAGES,
            IconName::Search,
            "menu-user-messages",
            tr(keys::Q_OXI_USER_MESSAGES),
            false,
            &self.frame.menu.items,
            cx,
            move |this, window, cx| {
                this.close_message_menu();
                this.search_messages_of(sender, window, cx);
            },
        ))
    }

    /// The chat's search with nothing typed, from `sender` alone.
    pub(in crate::ui) fn search_messages_of(
        &mut self,
        sender: MessageSender,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // What an open search looked for would narrow this one.
        if let Some(live) = self.live.as_mut() {
            live.driver.close_chat_search();
        } else if let Some(session) = self.demo_session.as_mut() {
            session.close_chat_search();
        }
        self.open_chat_search_ui(window, cx);
        if self.chat_search_is_open() {
            self.chat_search_pick_sender(Some(sender), window, cx);
        }
    }

    /// "Hide Message", or "Show Message Again" on one that shows for now.
    /// `album` is what the menu acts on: the message, or its whole album.
    pub(super) fn hide_message_row(
        &self,
        message: &HistoryMessage,
        album: &[MessageId],
        extended: bool,
        cx: &mut Context<Self>,
    ) -> Option<MenuRow> {
        let chat_id = message.chat_id;
        let session = self.session()?;
        let hidden = session.filters.hidden_by_hand(chat_id, message.id);
        // A message that is hidden can always be brought back.
        let offered = hidden || tools::prefs().hide.shows(extended);
        if !offered
            || message.pending()
            || message.is_deleted()
            || session.is_saved_messages(chat_id)
        {
            return None;
        }
        let ids = album.to_vec();
        let (icon, label) = if hidden {
            (IconName::Eye, keys::Q_OXI_UNHIDE_MESSAGE)
        } else {
            (IconName::EyeOff, keys::Q_OXI_HIDE_MESSAGE)
        };
        Some(menu_row(
            HIDE_MESSAGE,
            icon,
            "menu-hide-message",
            tr(label),
            false,
            &self.frame.menu.items,
            cx,
            move |this, _, cx| {
                this.close_message_menu();
                this.hide_messages(chat_id, &ids, !hidden, cx);
            },
        ))
    }

    fn hide_messages(
        &mut self,
        chat_id: ChatId,
        ids: &[MessageId],
        hide: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(session) = self.oxi_session_mut() {
            session.hide_messages(chat_id, ids, hide);
        }
        if hide {
            self.set_note(StatusNote::info(tr(keys::Q_OXI_MESSAGE_HIDDEN)));
        }
        cx.notify();
    }
}
