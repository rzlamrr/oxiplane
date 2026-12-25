//! The session of an account that is itself a bot: its chat list, unread
//! counts and history come from the messages it saw (`BotSeen`), since
//! TDLib keeps none of them for a bot.
use super::*;
use crate::ids::{ChatId, MessageId, RequestId};
use crate::telegram::envelope::{
    ChatKind, ChatList, ChatPositionUpdate, ChatsPayload, ParsedMessage,
};

/// The main-list order TDLib gives a chat without a pin
/// (`DialogDate`-based): the date of its last message, then the message.
fn main_order(date: i32, id: MessageId) -> i64 {
    (i64::from(date) << 32) | ((id.0 >> 20) & 0x7fff_ffff)
}

impl Session {
    /// Whether the account signed in here is a bot.
    pub fn is_bot_account(&self) -> bool {
        self.bot_seen().is_some()
    }

    pub(crate) fn bot_seen(&self) -> Option<&BotSeen> {
        self.bots.account.seen(self.my_user_id)
    }

    pub(crate) fn bot_seen_mut(&mut self) -> Option<&mut BotSeen> {
        self.bots.account.seen_mut(self.my_user_id)
    }

    /// The account's own id or a user arrived: settles whether this is a
    /// bot's account.
    pub(crate) fn note_bot_account(&mut self) {
        let Some(me) = self.my_user_id else {
            return;
        };
        if self.is_bot_user(me) {
            if !self.is_bot_account() {
                self.bots.account = BotAccount::bot(me);
            }
        } else if self.users.contains_key(&me) {
            self.bots.account = BotAccount::Person;
        }
    }

    /// `updateNewMessage` or a finished send: the message is remembered, and
    /// its chat moves up the list with it as the last message. TDLib sends a
    /// bot neither `updateChatLastMessage` nor `updateChatPosition`.
    pub(crate) fn note_bot_message(&mut self, message: &ParsedMessage) {
        if message.scheduling_state.is_some() {
            return;
        }
        let now_ms = unix_ms_now();
        let Some(seen) = self.bot_seen_mut() else {
            return;
        };
        let chat_id = message.chat_id;
        seen.remember(
            chat_id,
            message.id,
            message.is_outgoing,
            message.date,
            now_ms,
        );
        self.show_bot_last_message(message);
        self.sync_bot_unread(chat_id);
    }

    /// Puts `message` on its chat's row unless the row shows a newer one.
    fn show_bot_last_message(&mut self, message: &ParsedMessage) {
        let newer_shown = self
            .chats
            .get(&message.chat_id.0)
            .and_then(|chat| chat.last_message())
            .is_some_and(|last| (last.date, last.id.0) > (message.date, message.id.0));
        if newer_shown {
            return;
        }
        self.set_chat_last_message(message.chat_id, Some(message));
        self.place_bot_chat(message.chat_id, main_order(message.date, message.id));
    }

    fn place_bot_chat(&mut self, chat_id: ChatId, order: i64) {
        self.apply_position_fields(ChatPositionUpdate {
            chat_id,
            list: ChatList::Main,
            order,
            is_pinned: false,
            promotion: None,
        });
        self.sync_chat_order();
    }

    /// The row's unread count, from what was on screen here.
    fn sync_bot_unread(&mut self, chat_id: ChatId) {
        let Some((unread_count, last_read_inbox_message_id)) =
            self.bot_seen().and_then(|seen| seen.read_state(chat_id))
        else {
            return;
        };
        self.apply_chats_payload(
            ChatsPayload::UpdateChatReadInbox {
                chat_id,
                last_read_inbox_message_id,
                unread_count,
            },
            None,
            None,
            0,
        );
    }

    /// The chat is read up to `id`. A bot has no `viewMessages`.
    pub(crate) fn read_bot_chat(&mut self, chat_id: ChatId, id: MessageId) {
        let now_ms = unix_ms_now();
        if self
            .bot_seen_mut()
            .is_some_and(|seen| seen.read(chat_id, id, now_ms))
        {
            self.sync_bot_unread(chat_id);
        }
    }

    /// Messages were deleted. A row that showed one asks for the message
    /// before it.
    pub(crate) fn forget_bot_messages(&mut self, chat_id: ChatId, ids: &[MessageId]) {
        let ids: Vec<i64> = ids.iter().map(|id| id.0).collect();
        let now_ms = unix_ms_now();
        let Some(newest_gone) = self
            .bot_seen_mut()
            .map(|seen| seen.forget(chat_id, &ids, now_ms))
        else {
            return;
        };
        let shown_gone = self
            .chats
            .get(&chat_id.0)
            .and_then(|chat| chat.last_message())
            .is_some_and(|last| ids.contains(&last.id.0));
        if shown_gone {
            self.set_chat_last_message(chat_id, None);
        }
        if (newest_gone || shown_gone)
            && let Some(seen) = self.bot_seen_mut()
        {
            seen.want_top(chat_id);
        }
        self.sync_bot_unread(chat_id);
    }

    /// The ids a history page of a bot asks `getMessages` for in place of
    /// `getChatHistory(from, offset, limit)`, noted under `request`. `None`
    /// on a person's account.
    pub(crate) fn ask_bot_page(
        &mut self,
        request: RequestId,
        chat_id: ChatId,
        from: MessageId,
        offset: i32,
        limit: i32,
    ) -> Option<Vec<MessageId>> {
        let kind = self.chats.get(&chat_id.0).map(|chat| &chat.kind);
        let supergroup = matches!(kind, Some(ChatKind::Supergroup { .. }));
        // Private chats and basic groups share one run of ids per account:
        // TDLib returns those of this chat, so a page walks the run down.
        let shared = matches!(
            kind,
            Some(ChatKind::Private { .. } | ChatKind::BasicGroup { .. })
        );
        let limit = if shared { 100 } else { limit };
        let older = offset >= 0;
        // Previews and preloads neither move the walk nor pace it.
        let paged = older && self.requests.purpose(request) == Some(RequestPurpose::GetHistory);
        let seen = self.bot_seen_mut()?;
        let from = if older {
            seen.scan_from(chat_id, from)
        } else {
            from
        };
        let ids = seen.page(chat_id, supergroup || shared, from, offset, limit);
        if paged {
            seen.scan_asked(chat_id, request, &ids, unix_ms_now());
        }
        self.note_bot_ask(request, ids.clone());
        Some(ids.into_iter().map(MessageId).collect())
    }

    /// The next chat whose last message is to be asked for.
    pub(crate) fn next_bot_top(&mut self) -> Option<(ChatId, Vec<MessageId>)> {
        let (chat_id, ids) = self.bot_seen_mut()?.next_top()?;
        Some((chat_id, ids.into_iter().map(MessageId).collect()))
    }

    pub(crate) fn note_bot_ask(&mut self, request: RequestId, ids: Vec<i64>) {
        let requests = &self.requests;
        if let Some(seen) = self.bots.account.seen_mut(self.my_user_id) {
            seen.page_asked(request, ids, |id| requests.get(id).is_some());
        }
    }

    /// A `messages` answer on a bot's account: ids it was asked for and left
    /// out are deleted, and forgotten. True when the answer was a chat's
    /// last message, which is all it was for.
    pub(crate) fn apply_bot_messages(
        &mut self,
        messages: &[ParsedMessage],
        pending: Option<&PendingRequest>,
    ) -> bool {
        let Some(pending) = pending else {
            return false;
        };
        let top = pending.purpose == RequestPurpose::Bots(BotsPurpose::GetBotChatTop);
        let Some(chat_id) = pending.chat_id else {
            return top;
        };
        let Some(asked) = self.bot_seen_mut().map(|seen| seen.take_asked(pending.id)) else {
            return top;
        };
        let missing: Vec<MessageId> = asked
            .into_iter()
            .map(MessageId)
            .filter(|id| !messages.iter().any(|message| message.id == *id))
            .collect();
        if !missing.is_empty() {
            self.forget_bot_messages(chat_id, &missing);
        }
        if top {
            self.apply_bot_top(chat_id, messages);
        }
        top
    }

    /// The newest remembered messages of a chat arrived: the last one goes
    /// on its row. With none left the chat still takes its place by date.
    fn apply_bot_top(&mut self, chat_id: ChatId, messages: &[ParsedMessage]) {
        match messages.iter().max_by_key(|message| message.id.0) {
            Some(message) => {
                self.remember_message_files(&message.files);
                self.show_bot_last_message(message);
            }
            None => {
                if let Some(date) = self.bot_seen().and_then(|seen| seen.date(chat_id))
                    && self
                        .chats
                        .get(&chat_id.0)
                        .is_some_and(|chat| chat.main.is_none())
                {
                    self.place_bot_chat(chat_id, main_order(date, MessageId(0)));
                }
            }
        }
        self.sync_bot_unread(chat_id);
    }
}
