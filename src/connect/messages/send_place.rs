//! Where in a chat a send that finishes later goes: the forum topic, the
//! channel direct-messages conversation and the comments thread open when
//! the user tapped Send. A recording is finished off the UI thread, and by
//! the time the file is ready the user may have opened another topic,
//! thread or chat; the send uses what was fixed at the tap, never what is
//! open then.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ids::TopicId;
use crate::telegram::requests::{route_into_direct_topic, route_into_thread, silence_request};

/// A chat's send destination below the chat, fixed at Send.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SendPlace {
    /// The forum topic or direct-messages conversation (`topic_id`).
    pub topic: Option<TopicId>,
    /// The open comments or reply thread: its root, and the forum topic it
    /// lives in.
    pub thread: Option<(i64, Option<i32>)>,
}

impl<S: JsonSender> ConnectDriver<S> {
    /// Where a send from `chat_id`'s composer goes now.
    pub fn send_place(&self, chat_id: ChatId) -> SendPlace {
        SendPlace {
            topic: self.send_topic(chat_id),
            thread: self
                .session
                .thread_send_target(chat_id)
                .map(|(thread_id, _)| (thread_id, self.session.thread_forum_topic(chat_id))),
        }
    }

    /// A send request as the user wants messages to `chat_id` to go: without
    /// sound, and a little later in ghost mode. Every outgoing message passes
    /// here through [`Self::place_routed`] or `thread_routed`, so no kind of
    /// send can forget the choice.
    pub(crate) fn as_chosen(&self, chat_id: ChatId, json: String) -> String {
        let session = &self.session;
        let json = if session.sync.sends_silent(&session.account, chat_id.0) {
            silence_request(json)
        } else {
            json
        };
        if crate::oxi::sending::delays_sending(&session.account) && self.can_send_later(chat_id) {
            crate::oxi::sending::delayed(json, session.oxi.server_now())
        } else {
            json
        }
    }

    /// Whether Telegram schedules messages to this chat: bots schedule
    /// nothing, and secret chats, paid messages and channel direct messages
    /// go out at once.
    fn can_send_later(&self, chat_id: ChatId) -> bool {
        let session = &self.session;
        !session.is_bot_account()
            && !session.is_secret_chat(chat_id)
            && session.direct_messages_role(chat_id).is_none()
            && !session.paid_send_prices().contains_key(&chat_id.0)
    }

    /// `place`'s forum topic is closed (TDLib would refuse the send).
    pub(crate) fn place_is_closed(&self, chat_id: ChatId, place: &SendPlace) -> bool {
        let Some(topic_id) = place.topic.and_then(TopicId::forum_topic_id) else {
            return false;
        };
        self.session
            .threads
            .forum_topics
            .get(&chat_id.0)
            .and_then(|topics| topics.iter().find(|t| t.forum_topic_id == topic_id))
            .is_some_and(|topic| self.session.topic_closed_to_viewer(chat_id, topic))
    }

    /// [`ConnectDriver::thread_routed`] for `place` instead of what is open:
    /// a reply in a channel's direct messages All view goes to its
    /// message's conversation, and a send in a thread replies to its root.
    pub(crate) fn place_routed(&self, chat_id: ChatId, place: &SendPlace, json: String) -> String {
        let json = self.as_chosen(chat_id, json);
        let in_conversation = matches!(place.topic, Some(TopicId::DirectMessages { .. }));
        let json = if self.session.is_direct_messages_admin(chat_id) && !in_conversation {
            route_into_direct_topic(&json, |message_id| {
                self.session
                    .direct_topic_of_message(chat_id, MessageId(message_id))
                    .map(|topic| TopicId::DirectMessages {
                        direct_messages_chat_topic_id: topic,
                    })
            })
        } else {
            json
        };
        match place.thread {
            Some((thread_id, forum_topic)) => route_into_thread(&json, thread_id, forum_topic),
            None => json,
        }
    }
}
