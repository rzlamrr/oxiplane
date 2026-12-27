//! Deleting everything you wrote in a group. Telegram's one request for it
//! is for administrators, so this searches the group for your messages and
//! deletes them a page at a time, from the newest. The driver's tick sends
//! what [`OwnMessageClears::asks`] lists; it ends with the oldest message,
//! an error, [`OwnMessageClears::stop`] or the app closing.
use crate::ids::{ChatId, MessageId, RequestId};
use crate::lang::{keys, tr, tr_with};
use crate::state::{PendingRequest, Session, error_reason};
use crate::telegram::envelope::{ChannelMemberStatus, ChatKind, MessageContent};
use crate::telegram::envelope::{ParsedMessage, TdError};
use std::collections::VecDeque;

/// TDLib's most for one search page, and what one request deletes.
pub(crate) const PAGE: i32 = 100;
/// TDLib refuses a whole request over one message it cannot delete.
const REFUSED: i32 = 400;

/// The next request of a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OwnMessagesAsk {
    /// Search from this message on, 0 for the newest.
    Find(MessageId),
    Delete(Vec<MessageId>),
}

#[derive(Debug)]
enum Step {
    /// The driver's next tick asks.
    Due,
    Finding(RequestId, MessageId),
    Deleting(RequestId, Vec<MessageId>),
}

#[derive(Debug)]
struct Clear {
    chat_id: ChatId,
    step: Step,
    batches: VecDeque<Vec<MessageId>>,
    /// Where the next page starts; `None` past the oldest message.
    older: Option<MessageId>,
    deleted: usize,
    /// Messages Telegram would not delete.
    kept: usize,
}

impl Clear {
    fn waits_for(&self, request: RequestId) -> bool {
        match &self.step {
            Step::Due => false,
            Step::Finding(asked, _) | Step::Deleting(asked, _) => *asked == request,
        }
    }

    fn ask(&self) -> Option<OwnMessagesAsk> {
        if !matches!(self.step, Step::Due) {
            return None;
        }
        self.batches
            .front()
            .cloned()
            .map(OwnMessagesAsk::Delete)
            .or(self.older.map(OwnMessagesAsk::Find))
    }

    fn is_over(&self) -> bool {
        matches!(self.step, Step::Due) && self.batches.is_empty() && self.older.is_none()
    }
}

/// The groups being cleared, one value each.
#[derive(Debug, Default)]
pub(crate) struct OwnMessageClears {
    running: Vec<Clear>,
}

impl OwnMessageClears {
    pub(crate) fn is_running(&self, chat_id: ChatId) -> bool {
        self.running.iter().any(|clear| clear.chat_id == chat_id)
    }

    /// Nothing happens for a group that is being cleared already.
    pub(crate) fn start(&mut self, chat_id: ChatId) {
        if self.is_running(chat_id) {
            return;
        }
        self.running.push(Clear {
            chat_id,
            step: Step::Due,
            batches: VecDeque::new(),
            older: Some(MessageId(0)),
            deleted: 0,
            kept: 0,
        });
    }

    /// The rest stays. What is on its way to Telegram is still deleted.
    pub(crate) fn stop(&mut self, chat_id: ChatId) {
        self.running.retain(|clear| clear.chat_id != chat_id);
    }

    /// What each group waits to have sent.
    pub(crate) fn asks(&self) -> Vec<(ChatId, OwnMessagesAsk)> {
        self.running
            .iter()
            .filter_map(|clear| Some((clear.chat_id, clear.ask()?)))
            .collect()
    }

    pub(crate) fn asked(&mut self, chat_id: ChatId, request: RequestId, ask: OwnMessagesAsk) {
        let Some(clear) = self.running.iter_mut().find(|c| c.chat_id == chat_id) else {
            return;
        };
        clear.step = match ask {
            OwnMessagesAsk::Find(from) => {
                clear.older = None;
                Step::Finding(request, from)
            }
            OwnMessagesAsk::Delete(ids) => {
                clear.batches.pop_front();
                Step::Deleting(request, ids)
            }
        };
    }

    fn waiting_for(&mut self, request: RequestId) -> Option<&mut Clear> {
        self.running
            .iter_mut()
            .find(|clear| clear.waits_for(request))
    }

    /// A page of your messages. False when nothing here asked for it.
    fn found(&mut self, request: RequestId, ids: Vec<MessageId>, next: MessageId) -> bool {
        let Some(clear) = self.waiting_for(request) else {
            return false;
        };
        if let Step::Finding(_, from) = clear.step {
            // Only ever towards older messages, so that it ends.
            clear.older = (next.0 > 0 && (from.0 == 0 || next.0 < from.0)).then_some(next);
            if !ids.is_empty() {
                clear.batches.push_back(ids);
            }
            clear.step = Step::Due;
        }
        true
    }

    fn deleted(&mut self, request: RequestId) {
        if let Some(clear) = self.waiting_for(request)
            && let Step::Deleting(_, ids) = &clear.step
        {
            clear.deleted = clear.deleted.saturating_add(ids.len());
            clear.step = Step::Due;
        }
    }

    /// One message in the batch cannot be deleted: halve it until that one
    /// is alone. False when nothing here waited to delete it.
    fn refused(&mut self, request: RequestId) -> bool {
        let Some(clear) = self.waiting_for(request) else {
            return false;
        };
        let Step::Deleting(_, ids) = &mut clear.step else {
            return false;
        };
        let mut first = std::mem::take(ids);
        if first.len() > 1 {
            let second = first.split_off(first.len() / 2);
            clear.batches.push_front(second);
            clear.batches.push_front(first);
        } else {
            clear.kept = clear.kept.saturating_add(first.len());
        }
        clear.step = Step::Due;
        true
    }

    fn take(&mut self, over: impl Fn(&Clear) -> bool) -> Option<Clear> {
        let at = self.running.iter().position(over)?;
        Some(self.running.remove(at))
    }
}

impl Session {
    /// Whether "Delete my messages" is offered: a group you are in, on an
    /// account that may search.
    pub fn can_delete_own_messages(&self, chat_id: ChatId) -> bool {
        let Some(chat) = self.chats.get(&chat_id.0) else {
            return false;
        };
        let group = matches!(
            chat.kind,
            ChatKind::BasicGroup { .. }
                | ChatKind::Supergroup {
                    is_channel: false,
                    ..
                }
        );
        let away = matches!(
            chat.member_status(),
            Some(ChannelMemberStatus::Left | ChannelMemberStatus::Banned)
        );
        group
            && !away
            && self.my_user_id.is_some()
            && !self.is_bot_account()
            && self.direct_messages_role(chat_id).is_none()
    }

    pub fn deletes_own_messages(&self, chat_id: ChatId) -> bool {
        self.oxi.own_messages.is_running(chat_id)
    }

    /// Stop between two requests; the user sees what is left.
    pub fn stop_deleting_own_messages(&mut self, chat_id: ChatId) {
        self.oxi.own_messages.stop(chat_id);
    }

    /// `foundChatMessages`: false when it is not a page of this search.
    pub(crate) fn own_messages_found(
        &mut self,
        messages: &[ParsedMessage],
        next: MessageId,
        pending: Option<&PendingRequest>,
    ) -> bool {
        let Some(pending) = pending else {
            return false;
        };
        // Joining or renaming the group is no message of yours.
        let ids = messages
            .iter()
            .filter(|message| {
                message.is_outgoing && !matches!(message.content, MessageContent::Action(_))
            })
            .map(|message| message.id)
            .collect();
        if !self.oxi.own_messages.found(pending.id, ids, next) {
            return false;
        }
        self.finish_own_messages();
        true
    }

    pub(crate) fn own_messages_deleted(&mut self, pending: &PendingRequest) {
        self.oxi.own_messages.deleted(pending.id);
        self.finish_own_messages();
    }

    pub(crate) fn own_messages_failed(&mut self, err: &TdError, pending: &PendingRequest) {
        self.oxi.own_delete_failed(pending.id);
        if err.code == REFUSED && self.oxi.own_messages.refused(pending.id) {
            self.finish_own_messages();
            return;
        }
        if let Some(clear) = self
            .oxi
            .own_messages
            .take(|clear| clear.waits_for(pending.id))
        {
            self.messages.message_action_note.push(tr_with(
                keys::Q_OXI_OWN_STOPPED,
                &[
                    ("count", &clear.deleted.to_string()),
                    ("reason", &error_reason(err)),
                ],
            ));
        }
    }

    /// Say how it went for each group that is done.
    fn finish_own_messages(&mut self) {
        while let Some(clear) = self.oxi.own_messages.take(Clear::is_over) {
            let count = clear.deleted.to_string();
            let note = match (clear.deleted, clear.kept) {
                (0, 0) => tr(keys::Q_OXI_OWN_NONE).to_string(),
                (_, 0) => tr_with(keys::Q_OXI_OWN_DELETED, &[("count", &count)]),
                (_, kept) => tr_with(
                    keys::Q_OXI_OWN_DELETED_SOME,
                    &[("count", &count), ("kept", &kept.to_string())],
                ),
            };
            self.messages.message_action_note.push(note);
        }
    }
}
