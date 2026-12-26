//! Connect driver: deleting everything the user wrote in a group
//! ([`crate::oxi::own_messages`] keeps the order of it).
use super::*;
use crate::ids::TopicId;
use crate::oxi::own_messages::{OwnMessagesAsk, PAGE};
use crate::telegram::envelope::MessageSender;
use crate::telegram::requests::search_chat_messages_from;

impl<S: JsonSender> ConnectDriver<S> {
    /// Confirmed: search the group for the user's messages and delete them
    /// for everyone, a page a tick.
    pub fn delete_own_messages(&mut self, chat_id: ChatId) -> Result<(), ConnectSendError> {
        if !self.chats_path_active() || !self.session.can_delete_own_messages(chat_id) {
            return Err(ConnectSendError::InvalidRequest);
        }
        self.session.oxi.own_messages.start(chat_id);
        self.delete_own_messages_tick();
        Ok(())
    }

    /// Send what each group being cleared waits for.
    pub(crate) fn delete_own_messages_tick(&mut self) -> bool {
        if !self.chats_path_active() {
            return false;
        }
        let mut sent = false;
        for (chat_id, ask) in self.session.oxi.own_messages.asks() {
            sent |= self.send_own_messages_ask(chat_id, ask);
        }
        sent
    }

    /// A send that fails is tried again by the next tick.
    fn send_own_messages_ask(&mut self, chat_id: ChatId, ask: OwnMessagesAsk) -> bool {
        let (extra, json) = match &ask {
            OwnMessagesAsk::Find(from) => {
                let Some(user_id) = self.session.my_user_id else {
                    self.session.oxi.own_messages.stop(chat_id);
                    return false;
                };
                let extra = self
                    .session
                    .request(RequestPurpose::FindOwnMessages, Some(chat_id));
                let json = search_chat_messages_from(
                    extra,
                    chat_id,
                    &TopicId::None,
                    "",
                    Some(MessageSender::User { user_id }),
                    *from,
                    0,
                    PAGE,
                    None,
                );
                (extra, json)
            }
            OwnMessagesAsk::Delete(ids) => {
                let extra = self
                    .session
                    .request(RequestPurpose::DeleteOwnMessages, Some(chat_id));
                self.session.oxi.note_own_delete(extra, chat_id, ids);
                (extra, delete_messages(extra, chat_id, ids, true))
            }
        };
        if self.sender.send_json(&json).is_err() {
            self.session.requests.take(extra);
            self.session.oxi.own_delete_failed(extra);
            return false;
        }
        self.session.oxi.own_messages.asked(chat_id, extra, ask);
        true
    }
}
