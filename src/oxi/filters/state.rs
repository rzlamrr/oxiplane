//! What a session knows for filtering: the compiled rules, who is blocked
//! on this account and which chats show their hidden messages for now.

use super::engine::Engine;
use super::rules::dialog_id;
use crate::ids::{ChatId, MessageId};
use crate::telegram::envelope::{MessageOrigin, MessageSender};
use std::collections::HashSet;
use std::sync::Arc;

/// Who a message comes from, in the ways that can hide it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Provenance {
    pub sender: Option<MessageSender>,
    pub is_outgoing: bool,
    /// The user or channel a forward names as its author.
    pub forwarded_from: Option<MessageSender>,
    /// The inline bot it was sent through; 0 for none.
    pub via_bot_user_id: i64,
}

impl Provenance {
    /// Whether blocking `user_id` can hide or show the message.
    pub fn names_user(&self, user_id: i64) -> bool {
        let user = Some(MessageSender::User { user_id });
        self.sender == user || self.forwarded_from == user || self.via_bot_user_id == user_id
    }
}

/// The author a forward names; `None` when it hides them.
pub fn forward_author(origin: &MessageOrigin) -> Option<MessageSender> {
    match origin {
        MessageOrigin::User { user_id } => Some(MessageSender::User { user_id: user_id.0 }),
        MessageOrigin::Chat { chat_id, .. } | MessageOrigin::Channel { chat_id, .. } => {
            Some(MessageSender::Chat { chat_id: chat_id.0 })
        }
        MessageOrigin::HiddenUser { .. } => None,
    }
}

/// A sender's id as the rules write it.
pub fn sender_dialog(sender: MessageSender) -> i64 {
    match sender {
        MessageSender::User { user_id } => user_id,
        MessageSender::Chat { chat_id } => dialog_id(ChatId(chat_id)),
    }
}

/// One session's filter state.
pub struct FilterState {
    engine: Arc<Engine>,
    /// Chats whose hidden messages show until the app closes ("Show
    /// hidden").
    showing: HashSet<i64>,
    /// Messages hidden one by one from their menu, until the app closes.
    by_hand: HashSet<(i64, i64)>,
    /// Users known to be blocked, from every update and answer that says
    /// so.
    blocked: HashSet<i64>,
    /// How much of the block list was loaded when the last page was asked
    /// for, so a page that brings nothing new is not asked for again.
    pub(crate) block_pages_asked: Option<usize>,
    revision: u64,
}

impl Default for FilterState {
    fn default() -> Self {
        Self {
            engine: super::engine::current(),
            showing: HashSet::new(),
            by_hand: HashSet::new(),
            blocked: HashSet::new(),
            block_pages_asked: None,
            revision: 0,
        }
    }
}

impl FilterState {
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Moves when an answer about any message may have changed.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn set_engine(&mut self, engine: Arc<Engine>) {
        self.engine = engine;
        self.revision = self.revision.wrapping_add(1);
    }

    /// Whether `user_id` is known to be blocked.
    pub fn is_blocked(&self, user_id: i64) -> bool {
        self.blocked.contains(&user_id)
    }

    /// `user_id` is blocked or not; says whether that is news that hides or
    /// shows messages.
    pub(crate) fn note_blocked(&mut self, user_id: i64, blocked: bool) -> bool {
        let changed = if blocked {
            self.blocked.insert(user_id)
        } else {
            self.blocked.remove(&user_id)
        };
        let rules = self.engine.rules();
        let matters = changed && rules.enabled && rules.hide_from_blocked;
        if matters {
            self.revision = self.revision.wrapping_add(1);
        }
        matters
    }

    pub fn shows_hidden(&self, chat_id: ChatId) -> bool {
        self.showing.contains(&chat_id.0)
    }

    pub(crate) fn set_shows_hidden(&mut self, chat_id: ChatId, show: bool) {
        let changed = if show {
            self.showing.insert(chat_id.0)
        } else {
            self.showing.remove(&chat_id.0)
        };
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Whether the user's rules are on.
    pub fn is_on(&self) -> bool {
        self.engine.rules().enabled
    }

    /// Whether anything can be hidden at all: the quick way out of every
    /// question while nothing is.
    pub fn may_hide(&self) -> bool {
        self.is_on() || !self.by_hand.is_empty()
    }

    /// Whether the user hid this message from its menu.
    pub fn hidden_by_hand(&self, chat_id: ChatId, id: MessageId) -> bool {
        self.by_hand.contains(&(chat_id.0, id.0))
    }

    /// Hide `ids` in `chat_id`, or stop hiding them.
    pub(crate) fn set_hidden_by_hand(&mut self, chat_id: ChatId, ids: &[MessageId], hide: bool) {
        for id in ids {
            let key = (chat_id.0, id.0);
            if hide {
                self.by_hand.insert(key);
            } else {
                self.by_hand.remove(&key);
            }
        }
        self.revision = self.revision.wrapping_add(1);
    }

    /// Whether messages of `sender` are hidden in `chat_id`. Never a
    /// chat's own voice: a blocked person's private chat, or a channel's
    /// posts in the channel.
    pub fn hides_sender(&self, chat_id: ChatId, sender: MessageSender) -> bool {
        let dialog = sender_dialog(sender);
        if !self.is_on() || dialog == dialog_id(chat_id) {
            return false;
        }
        self.hides_author(sender)
    }

    fn hides_author(&self, sender: MessageSender) -> bool {
        let user_blocked = match sender {
            MessageSender::User { user_id } => {
                self.engine.rules().hide_from_blocked && self.is_blocked(user_id)
            }
            MessageSender::Chat { .. } => false,
        };
        user_blocked || self.engine.is_shadow_banned(sender_dialog(sender))
    }

    /// Whether who sent, wrote or carried a message hides it in the chat
    /// the rules call `dialog`.
    pub fn hides_provenance(&self, dialog: i64, from: &Provenance) -> bool {
        // In the chat of a blocked person, or in a channel, its own
        // messages stay: the chat was opened on purpose.
        if !self.is_on()
            || from.is_outgoing
            || from
                .sender
                .is_none_or(|sender| sender_dialog(sender) == dialog)
        {
            return false;
        }
        from.sender.is_some_and(|sender| self.hides_author(sender))
            || from
                .forwarded_from
                .is_some_and(|author| self.hides_author(author))
            || (from.via_bot_user_id != 0
                && self.hides_author(MessageSender::User {
                    user_id: from.via_bot_user_id,
                }))
    }
}
