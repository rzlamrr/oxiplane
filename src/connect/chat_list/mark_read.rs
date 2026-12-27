//! Chat-row "Mark as read": reads the whole chat, as tdesktop's
//! `MarkAsReadMenu::MarkAsReadThread` does.
use super::*;
use crate::state::{ThreadsPurpose, UnreadJumpKind};
use crate::telegram::envelope::MessageContent;

impl<S: JsonSender> ConnectDriver<S> {
    /// Mark the whole chat read (tdesktop `MarkAsReadThread`):
    /// - `viewMessages` with `force_read` on the chat's newest message
    ///   (`Histories::readInbox` reads till `lastServerMessage`, never
    ///   the newest row of whatever history page happens to be loaded);
    /// - every loaded forum topic with unread messages reads till its
    ///   own last message (`forum->enumerateTopics`);
    /// - unread mentions and reactions clear (`readAllChatMentions`,
    ///   `readAllChatReactions`);
    /// - the manual marked-unread flag is cleared.
    ///
    /// `Ok(None)` = nothing unread or nothing could be sent.
    pub fn mark_chat_as_read(
        &mut self,
        chat_id: ChatId,
    ) -> Result<Option<RequestId>, ConnectSendError> {
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let Some(chat) = self
            .session
            .chats
            .get(&chat_id.0)
            .filter(|chat| chat.supported())
        else {
            return Err(ConnectSendError::InvalidRequest);
        };
        let unread = chat.unread_count > 0;
        let marked = chat.is_marked_as_unread;
        let mentions = chat.unread_mention_count > 0;
        let reactions = chat.unread_reaction_count > 0;
        let topics = self.session.unread_forum_topics(chat_id);
        if !unread && !marked && !mentions && !reactions && topics.is_empty() {
            return Ok(None);
        }
        let mut sent: Option<RequestId> = None;
        if unread && let Some(id) = self.session.mark_read_target(chat_id) {
            sent = self.read_chat_inbox_till(chat_id, id)?.or(sent);
        }
        for forum_topic_id in topics {
            sent = self
                .mark_forum_topic_read(chat_id, forum_topic_id)?
                .or(sent);
        }
        if mentions {
            self.read_all_chat_unread_markers(chat_id, UnreadJumpKind::Mention)?;
        }
        if reactions {
            self.read_all_chat_unread_markers(chat_id, UnreadJumpKind::Reaction)?;
        }
        if marked {
            sent = self.toggle_chat_marked_as_unread(chat_id, false)?.or(sent);
        }
        Ok(sent)
    }

    /// Ghost mode's "read after reply": the chats a message was just sent
    /// to are read, a forum by the topic alone. Comment threads and channel
    /// direct messages stay unread: reading them would read the whole chat.
    pub(crate) fn read_replied_chats(&mut self) -> bool {
        use crate::telegram::envelope::MessageTopic;
        if !self.chats_path_active() {
            return false;
        }
        let mut sent = false;
        for (chat_id, topic) in self.session.oxi.take_replied() {
            // A read still out may stop short of the reply.
            let purpose = match topic {
                Some(MessageTopic::Forum(forum_topic_id)) => {
                    RequestPurpose::Threads(ThreadsPurpose::ReadForumTopic { forum_topic_id })
                }
                _ => RequestPurpose::ReadChatInbox,
            };
            if self.session.requests.has_purpose_for_chat(purpose, chat_id) {
                self.session.oxi.read_replied_later(chat_id, topic);
                continue;
            }
            let read = match topic {
                Some(MessageTopic::Forum(topic_id)) => {
                    self.mark_forum_topic_read(chat_id, topic_id)
                }
                None => match self.session.mark_read_target(chat_id) {
                    Some(id) => self.read_chat_inbox_till(chat_id, id),
                    None => Ok(None),
                },
                Some(_) => Ok(None),
            };
            match read {
                Ok(asked) => sent |= asked.is_some(),
                // The chat is gone or has no topics now.
                Err(ConnectSendError::InvalidRequest) => {}
                Err(_) => self.session.oxi.read_replied_later(chat_id, topic),
            }
        }
        sent
    }

    /// Read the chat on screen up to `message_id`, and mark its voice or
    /// video message as played, whatever ghost mode holds back: the menu's
    /// "Read Up to Here". `Ok(None)` when there is nothing to report (your
    /// own message, or a row that is only on this device).
    pub fn read_up_to_message(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
    ) -> Result<Option<RequestId>, ConnectSendError> {
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let Some(message) = self
            .session
            .loaded_message(chat_id, message_id)
            .filter(|message| crate::oxi::kept::can_be_read(message))
        else {
            return Ok(None);
        };
        // A timer would start running: only opening the message does that.
        let unplayed = message.self_destruct.is_none()
            && match &message.content {
                MessageContent::VoiceNote(voice) => !voice.is_listened,
                MessageContent::VideoNote(video) => !video.is_viewed,
                _ => false,
            };
        if self.session.is_bot_account() {
            self.session.read_bot_chat(chat_id, message_id);
            return Ok(None);
        }
        let source = self.shown_messages_source(chat_id);
        let extra = self
            .session
            .request(RequestPurpose::ReadChatInbox, Some(chat_id));
        let request = view_messages(extra, chat_id, &[message_id], source, true);
        if let Err(err) = self.sender.send_json(&request) {
            self.session.requests.take(extra);
            return Err(err);
        }
        if unplayed {
            self.open_voice_content(chat_id, message_id)?;
        }
        Ok(Some(extra))
    }

    /// Ghost mode's "read after reply", for a reaction, a vote or a bot's
    /// button: the chat is read up to the message acted on. The action went
    /// out already, so a failed read is let go.
    pub(crate) fn read_after_action(&mut self, chat_id: ChatId, message_id: MessageId) {
        let prefs = crate::oxi::prefs(&self.session.account);
        if prefs.hides(crate::oxi::Hide::Read) && prefs.read_after_reply {
            let _ = self.read_up_to_message(chat_id, message_id);
        }
    }

    /// `viewMessages` on `id` with `messageSourceChatList` and
    /// `force_read`: TDLib reads the chat's inbox up to that message and
    /// confirms with `updateChatReadInbox`. Kept apart from the open
    /// chat's on-screen `ViewMessages` so a view in flight never swallows
    /// the read.
    fn read_chat_inbox_till(
        &mut self,
        chat_id: ChatId,
        id: MessageId,
    ) -> Result<Option<RequestId>, ConnectSendError> {
        if self.session.is_bot_account() {
            self.session.read_bot_chat(chat_id, id);
            return Ok(None);
        }
        let purpose = RequestPurpose::ReadChatInbox;
        if self.session.requests.has_purpose_for_chat(purpose, chat_id) {
            return Ok(None);
        }
        let extra = self.session.request(purpose, Some(chat_id));
        if let Err(err) = self.sender.send_json(&view_messages(
            extra,
            chat_id,
            &[id],
            "messageSourceChatList",
            true,
        )) {
            self.session.requests.take(extra);
            return Err(err);
        }
        Ok(Some(extra))
    }
}
