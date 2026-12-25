//! Connect driver: an account that is itself a bot. TDLib refuses it
//! `loadChats` and `getChatHistory`; the chat list and the history come
//! from the messages the session remembers (`Session::is_bot_account`).
use super::*;
use crate::ids::{ChatId, MessageId, RequestId};
use crate::state::{BotsPurpose, RequestPurpose};
use crate::telegram::envelope::AuthorizationState;
use crate::telegram::requests::{get_chat_history, get_me, get_messages};

/// Chats whose last message is asked for at once. A restart asks for every
/// remembered chat's, and each may go to the server.
const TOPS_AT_ONCE: usize = 8;

impl<S: JsonSender> ConnectDriver<S> {
    /// After each ingest and tick: asks for the last messages still owed,
    /// a few at a time (each answer lets the next out).
    pub(crate) fn pump_bot_account(&mut self) {
        if !self.chats_path_active() {
            return;
        }
        if !self.session.is_bot_account() {
            self.probe_unknown_account();
            return;
        }
        // Its own profile text, held before the profile box opens (asked
        // once).
        if let Some(me) = self.session.my_user_id {
            let _ = self.ensure_user_full_info(me);
        }
        let purpose = RequestPurpose::Bots(BotsPurpose::GetBotChatTop);
        let requests = &self.session.requests;
        let out = requests
            .pending_ids()
            .into_iter()
            .filter(|id| requests.purpose(*id) == Some(purpose))
            .count();
        for _ in out..TOPS_AT_ONCE {
            let Some((chat_id, ids)) = self.session.next_bot_top() else {
                return;
            };
            let extra = self.session.request(purpose, Some(chat_id));
            if self
                .sender
                .send_json(&get_messages(extra, chat_id, &ids))
                .is_err()
            {
                self.session.requests.take(extra);
                return;
            }
            self.session
                .note_bot_ask(extra, ids.iter().map(|id| id.0).collect());
        }
    }

    /// The chat list failed to load and TDLib has not said who the account
    /// is: it may be a bot whose remembered chats are lost. `getMe` answers
    /// it, once.
    fn probe_unknown_account(&mut self) {
        let unknown = self
            .session
            .my_user_id
            .is_some_and(|me| !self.session.users.contains_key(&me));
        if !unknown
            || self.session.chat_list.main_paging.retry().is_none()
            || !self.session.users_state.my_id_probe.is_idle()
        {
            return;
        }
        let extra = self.session.request(RequestPurpose::GetMe, None);
        if self.sender.send_json(&get_me(extra)).is_err() {
            self.session.requests.take(extra);
            return;
        }
        self.session.users_state.my_id_probe.begin_with(extra);
    }

    /// The bot account's share of a tick: writes what it remembers when a
    /// write is due at `now_ms`.
    pub(crate) fn bot_account_tick(&mut self, now_ms: u64) {
        // A log-out wipes the file: nothing is written once it started.
        if !matches!(self.session.auth, AuthorizationState::Ready)
            || matches!(
                self.session.shutdown,
                crate::state::ShutdownPhase::LogoutRequested(_)
            )
        {
            return;
        }
        // An older page held back for pacing, or the walk past an empty one.
        if let Some(chat_id) = self
            .session
            .bot_seen_mut()
            .and_then(|seen| seen.take_scan_due(now_ms))
            && self.session.open_chat_id() == Some(chat_id)
        {
            let _ = self.fetch_history();
        }
        if let Some(chats) = self
            .session
            .bot_seen_mut()
            .and_then(|seen| seen.take_due(now_ms))
        {
            crate::state::save_bot_chats(&self.paths.root, chats);
        }
    }

    /// `getChatHistory`, or what stands in for it on a bot's account.
    pub(crate) fn chat_history_request(
        &mut self,
        extra: RequestId,
        chat_id: ChatId,
        from: MessageId,
        offset: i32,
        limit: i32,
    ) -> String {
        match self
            .session
            .ask_bot_page(extra, chat_id, from, offset, limit)
        {
            Some(ids) => get_messages(extra, chat_id, &ids),
            None => get_chat_history(extra, chat_id, from, offset, limit, false),
        }
    }
}
