//! Messages kept after someone deleted or edited them.
//!
//! TDLib drops a deleted message from its database before it sends
//! `updateDeleteMessages`, so what is kept is Oxiplane's own copy: the row a
//! view has loaded, or the one in [`OxiState::recent`] for a chat nobody
//! opened. A kept row stays in the history with `extras.deleted_at` set and
//! is put back whenever its part of the history loads again.
//!
//! Never kept: messages you delete yourself, secret chats, and messages
//! with a self-destruct or auto-delete timer. Their sender (or you) chose
//! that they disappear.
use super::shared_prefs;
use crate::ids::{AccountKey, ChatId, MessageId, RequestId};
use crate::state::{
    HistoryMessage, PendingRequest, RequestPurpose, Session, ThreadsPurpose, TopicHistory,
};
use crate::telegram::envelope::{MessageContent, MessageTopic, effective_content};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::Arc;

/// New messages remembered, over all chats, so that a deletion or an edit in
/// a chat that is not loaded can still be kept.
const RECENT_MAX: usize = 2_000;
const KEPT_MAX: usize = 5_000;
/// Messages whose earlier versions are kept, and versions of each.
const EDITED_MAX: usize = 2_000;
const VERSIONS_MAX: usize = 50;

type Key = (i64, i64);

/// A map by (chat, message) that drops its oldest entries past `max`.
#[derive(Debug)]
struct Bounded<V> {
    map: BTreeMap<Key, V>,
    /// The keys of `map` in the order they came.
    order: VecDeque<Key>,
    max: usize,
    /// Counts what was put in or taken out, so a save knows it is due.
    changes: u64,
}

impl<V> Bounded<V> {
    fn new(max: usize) -> Self {
        Self {
            map: BTreeMap::new(),
            order: VecDeque::new(),
            max,
            changes: 0,
        }
    }

    /// Put `older` entries (oldest first) in front of the ones here, which
    /// win over an older one for the same message and are never dropped for
    /// them.
    fn prepend(&mut self, older: impl DoubleEndedIterator<Item = (Key, V)>) {
        for (key, value) in older.rev() {
            if self.map.len() >= self.max {
                break;
            }
            if let std::collections::btree_map::Entry::Vacant(free) = self.map.entry(key) {
                free.insert(value);
                self.order.push_front(key);
            }
        }
    }

    fn newest_first(&self) -> impl Iterator<Item = (Key, &V)> {
        self.order
            .iter()
            .rev()
            .filter_map(|key| Some((*key, self.map.get(key)?)))
    }

    fn insert(&mut self, key: Key, value: V) {
        self.changes = self.changes.wrapping_add(1);
        if self.map.insert(key, value).is_none() {
            self.order.push_back(key);
        }
        while self.map.len() > self.max
            && let Some(oldest) = self.order.pop_front()
        {
            self.map.remove(&oldest);
        }
    }

    /// Take out what is here of `keys`. The queue is gone through once,
    /// however many there are.
    fn remove_all(&mut self, keys: impl IntoIterator<Item = Key>, mut taken: impl FnMut(Key, V)) {
        let mut last = None;
        let mut count = 0_usize;
        for key in keys {
            if let Some(value) = self.map.remove(&key) {
                taken(key, value);
                last = Some(key);
                count = count.saturating_add(1);
            }
        }
        let Some(last) = last else {
            return;
        };
        self.changes = self.changes.wrapping_add(1);
        if count == 1 {
            self.order.retain(|key| *key != last);
        } else {
            let map = &self.map;
            self.order.retain(|key| map.contains_key(key));
        }
    }

    fn remove_chat(&mut self, chat_id: ChatId) {
        self.changes = self.changes.wrapping_add(1);
        self.map.retain(|(chat, _), _| *chat != chat_id.0);
        self.order.retain(|(chat, _)| *chat != chat_id.0);
    }

    fn clear(&mut self) {
        self.changes = self.changes.wrapping_add(1);
        self.map.clear();
        self.order.clear();
    }

    fn of_chat(&self, chat_id: ChatId) -> impl Iterator<Item = &V> {
        self.map
            .range((chat_id.0, i64::MIN)..=(chat_id.0, i64::MAX))
            .map(|(_, value)| value)
    }
}

/// One earlier text of an edited message.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EditVersion {
    pub text: String,
    /// When this text was sent or last edited (unix seconds).
    pub date: i32,
}

/// What an earlier run kept (`super::kept_store`), oldest first.
#[derive(Debug, Default)]
pub(crate) struct Saved {
    pub(super) kept: Vec<Arc<HistoryMessage>>,
    pub(super) edits: Vec<(Key, Arc<[EditVersion]>)>,
}

/// All that is kept at one moment, newest first. It shares the messages, so
/// taking it is cheap and another thread can write them down.
#[derive(Default)]
pub(super) struct Snapshot {
    pub(super) kept: Vec<Arc<HistoryMessage>>,
    pub(super) edits: Vec<(Key, Arc<[EditVersion]>)>,
}

/// What one account keeps.
#[derive(Debug)]
pub struct OxiState {
    recent: Bounded<HistoryMessage>,
    /// Never changed in place: a save may be reading them.
    kept: Bounded<Arc<HistoryMessage>>,
    edits: Bounded<Arc<[EditVersion]>>,
    /// Messages this app asked TDLib to delete, by the request.
    own_deletes: HashMap<Key, RequestId>,
    /// Chats (with the forum topic) a message was just sent to, to be read
    /// by the driver's next tick.
    replied: Vec<(ChatId, Option<MessageTopic>)>,
    /// Groups being cleared of the user's own messages.
    pub(crate) own_messages: super::own_messages::OwnMessageClears,
    /// How far Telegram's clock is ahead of this computer's, in seconds.
    clock_ahead: i64,
}

impl Default for OxiState {
    fn default() -> Self {
        Self {
            recent: Bounded::new(RECENT_MAX),
            kept: Bounded::new(KEPT_MAX),
            edits: Bounded::new(EDITED_MAX),
            own_deletes: HashMap::new(),
            replied: Vec::new(),
            own_messages: Default::default(),
            clock_ahead: 0,
        }
    }
}

impl OxiState {
    /// `request` deletes these for the user: their rows go as usual.
    pub(crate) fn note_own_delete(
        &mut self,
        request: RequestId,
        chat_id: ChatId,
        ids: &[MessageId],
    ) {
        self.own_deletes
            .extend(ids.iter().map(|id| ((chat_id.0, id.0), request)));
    }

    /// `request` was not sent or was refused: what it named is still there.
    pub(crate) fn own_delete_failed(&mut self, request: RequestId) {
        self.own_deletes.retain(|_, asked| *asked != request);
    }

    /// A new message arrived; `row` is built only when it is remembered.
    pub(crate) fn note_new(&mut self, row: impl FnOnce() -> HistoryMessage) {
        let prefs = shared_prefs();
        if !prefs.keep_deleted && !prefs.keep_edits {
            return;
        }
        let row = row();
        if may_keep(&row) {
            self.recent.insert((row.chat_id.0, row.id.0), row);
        }
    }

    /// TDLib's `unix_time` option, sent when it learns the server's time.
    pub(crate) fn note_server_time(&mut self, unix_time: i64) {
        self.clock_ahead = unix_time.saturating_sub(crate::clock::unix_now_secs());
    }

    /// Telegram's time now, as far as TDLib said.
    pub(crate) fn server_now(&self) -> i64 {
        crate::clock::unix_now_secs().saturating_add(self.clock_ahead)
    }

    pub(crate) fn note_sent(
        &mut self,
        account: &AccountKey,
        chat_id: ChatId,
        topic: Option<MessageTopic>,
    ) {
        let prefs = super::prefs(account);
        if prefs.hides(super::Hide::Read)
            && prefs.read_after_reply
            && !self.replied.contains(&(chat_id, topic))
        {
            self.replied.push((chat_id, topic));
        }
    }

    /// A chat [`Self::take_replied`] gave that could not be read yet.
    pub(crate) fn read_replied_later(&mut self, chat_id: ChatId, topic: Option<MessageTopic>) {
        if !self.replied.contains(&(chat_id, topic)) {
            self.replied.push((chat_id, topic));
        }
    }

    pub(crate) fn take_replied(&mut self) -> Vec<(ChatId, Option<MessageTopic>)> {
        std::mem::take(&mut self.replied)
    }

    /// The earlier texts of a message, oldest first.
    pub fn versions(&self, chat_id: ChatId, message_id: MessageId) -> &[EditVersion] {
        self.edits
            .map
            .get(&(chat_id.0, message_id.0))
            .map_or(&[], AsRef::as_ref)
    }

    /// Moves on with every change to what is saved (`super::kept_store`).
    pub(crate) fn changes(&self) -> u64 {
        self.kept.changes.wrapping_add(self.edits.changes)
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        let kept = self.kept.newest_first();
        let edits = self.edits.newest_first();
        Snapshot {
            kept: kept.map(|(_, row)| row.clone()).collect(),
            edits: edits.map(|(key, texts)| (key, texts.clone())).collect(),
        }
    }

    /// How many deleted messages are kept, and how many messages have
    /// earlier texts.
    pub fn kept_counts(&self) -> (usize, usize) {
        (self.kept.map.len(), self.edits.map.len())
    }

    pub fn is_kept(&self, chat_id: ChatId, message_id: MessageId) -> bool {
        self.kept.map.contains_key(&(chat_id.0, message_id.0))
    }
}

/// Whether Telegram can be told this message was read: someone else's, sent,
/// and still there.
pub fn can_be_read(row: &HistoryMessage) -> bool {
    row.id.0 > 0 && !row.is_outgoing && !row.pending() && !row.is_deleted()
}

/// Whether this row may outlive its deletion, whatever the chat.
fn may_keep(row: &HistoryMessage) -> bool {
    row.id.0 > 0
        && !row.pending()
        && row.self_destruct.is_none()
        && row.auto_delete.is_none()
        && row.ephemeral.is_none()
        && !matches!(
            row.content,
            MessageContent::Action(_) | MessageContent::ChatTtlChanged { .. }
        )
}

/// The text or caption a person can edit.
pub fn editable_text(content: &MessageContent) -> Option<String> {
    let text = match content {
        MessageContent::Text(text) => text.text.clone(),
        MessageContent::Photo(photo) => photo.caption.clone(),
        MessageContent::Document(document) => document.caption.clone(),
        MessageContent::Animation(animation) => animation.caption.clone(),
        MessageContent::Video(video) => video.caption.clone(),
        MessageContent::Audio(audio) => audio.caption.clone(),
        MessageContent::VoiceNote(note) => note.caption.clone(),
        MessageContent::RichMessage(rich) => rich.copy_text(),
        _ => return None,
    };
    (!text.is_empty()).then_some(text)
}

impl Session {
    /// The user's own request is what removes messages of this chat now.
    /// TDLib deletes locally first, so the update comes before the answer.
    fn clearing_chat(&self, chat_id: ChatId) -> bool {
        !self
            .requests
            .ids_for_chat_where(chat_id, |purpose| {
                clears_whole_chat(purpose)
                    || matches!(
                        purpose,
                        RequestPurpose::DeleteChatMessagesByDate
                            | RequestPurpose::DeleteChatMessagesBySender
                            | RequestPurpose::Threads(
                                ThreadsPurpose::DeleteForumTopic { .. }
                                    | ThreadsPurpose::DeleteSavedMessagesTopicHistory { .. }
                                    | ThreadsPurpose::DeleteDirectMessagesChatTopicHistory { .. }
                            )
                    )
            })
            .is_empty()
    }

    /// The user cleared or deleted the chat: its kept copies go too.
    pub(crate) fn kept_chat_cleared(&mut self, answered: &PendingRequest) {
        let Some(chat_id) = answered
            .chat_id
            .filter(|_| clears_whole_chat(answered.purpose))
        else {
            return;
        };
        let kept: Vec<MessageId> = self.oxi.kept.of_chat(chat_id).map(|row| row.id).collect();
        self.forget_kept_messages(chat_id, &kept);
        self.oxi.recent.remove_chat(chat_id);
        self.oxi.edits.remove_chat(chat_id);
    }

    fn is_chat_with_bot(&self, chat_id: ChatId) -> bool {
        self.chats
            .get(&chat_id.0)
            .is_some_and(|chat| self.is_regular_bot_chat(&chat.kind))
    }

    /// `updateDeleteMessages` for good: keep what may be kept and mark it.
    /// Returns the ids whose rows stay.
    pub(crate) fn keep_deleted_messages(
        &mut self,
        chat_id: ChatId,
        message_ids: &[MessageId],
    ) -> HashSet<MessageId> {
        let mut stay = HashSet::new();
        let refused = !shared_prefs().keep_deleted
            || self.is_secret_chat(chat_id)
            || self.clearing_chat(chat_id)
            || (!shared_prefs().keep_from_bots && self.is_chat_with_bot(chat_id));
        let now = i32::try_from(crate::local_time::now_unix()).unwrap_or(i32::MAX);
        let mut recent = HashMap::new();
        self.oxi.recent.remove_all(
            message_ids.iter().map(|id| (chat_id.0, id.0)),
            |key, row| {
                if !refused {
                    recent.insert(key, row);
                }
            },
        );
        let mut gone = HashSet::new();
        for id in message_ids {
            let key = (chat_id.0, id.0);
            let own = self.oxi.own_deletes.remove(&key).is_some()
                | super::agent_deletes::take(&self.account, chat_id, *id);
            if refused || own {
                gone.insert(key);
            }
        }
        self.oxi.edits.remove_all(gone.iter().copied(), |_, _| {});
        self.oxi.kept.remove_all(gone.iter().copied(), |_, _| {});
        for id in message_ids {
            let key = (chat_id.0, id.0);
            if gone.contains(&key) {
                continue;
            }
            let Some(mut row) = self
                .loaded_message(chat_id, *id)
                .cloned()
                .or_else(|| recent.remove(&key))
                .filter(may_keep)
            else {
                continue;
            };
            if row.extras.deleted_at == 0 {
                row.extras.deleted_at = now;
            }
            let deleted_at = row.extras.deleted_at;
            self.edit_loaded_message(chat_id, *id, |message| {
                message.extras.deleted_at = deleted_at;
            });
            self.oxi.kept.insert(key, Arc::new(row));
            stay.insert(*id);
        }
        if !stay.is_empty() {
            self.restore_kept_messages(chat_id);
        }
        stay
    }

    /// Put kept rows back where the loaded history covers them: a page that
    /// just loaded came from TDLib, which no longer has them.
    pub(crate) fn restore_kept_messages(&mut self, chat_id: ChatId) {
        let kept = &self.oxi.kept;
        if kept.of_chat(chat_id).next().is_none() {
            return;
        }
        let latest = self
            .chats
            .get(&chat_id.0)
            .and_then(|chat| chat.last_message())
            .map_or(0, |last| last.id.0);
        if let Some(history) = self.histories.get_mut(&chat_id.0) {
            let window = Window {
                oldest: history.oldest_id(),
                newest: history.newest_id(),
                from_start: history.loaded_complete(),
                to_end: !history.stops_short_of(latest),
            };
            for row in kept.of_chat(chat_id) {
                if let Some(loaded) = history.messages.get_mut(&row.id.0) {
                    // A page asked for before the deletion brought it back.
                    loaded.extras.deleted_at = row.extras.deleted_at;
                } else if window.covers(row.id) {
                    history
                        .messages
                        .insert(row.id.0, HistoryMessage::clone(row));
                }
            }
        }
        for ((topic_chat, topic_id), topic) in self.threads.topic_histories.iter_mut() {
            if *topic_chat != chat_id.0 {
                continue;
            }
            restore_in(topic, kept.of_chat(chat_id), |row| {
                row.extras.topic == Some(MessageTopic::Forum(*topic_id))
            });
        }
    }

    /// [`Self::restore_kept_messages`] for the comment thread each window
    /// shows. Its pages are asked for in the chat it was opened from, so
    /// this runs for whatever chat answered.
    pub(crate) fn restore_kept_in_threads(&mut self) {
        if self.oxi.kept.map.is_empty() {
            return;
        }
        self.in_every_view(|session| {
            let Some(thread) = session.threads.thread.as_mut() else {
                return;
            };
            let in_thread = Some(MessageTopic::Thread(thread.thread_id));
            let rows = session.oxi.kept.of_chat(thread.chat_id);
            restore_in(&mut thread.history, rows, |row| {
                row.extras.topic == in_thread
            });
        });
    }

    /// The deleted messages kept from a chat, newest first; in an open
    /// forum topic, that topic's.
    pub fn kept_messages(&self, chat_id: ChatId) -> Vec<&HistoryMessage> {
        let topic = (self.open_chat_id() == Some(chat_id))
            .then(|| self.open_forum_topic())
            .flatten()
            .map(MessageTopic::Forum);
        let mut rows: Vec<&HistoryMessage> = self
            .oxi
            .kept
            .of_chat(chat_id)
            .map(Arc::as_ref)
            .filter(|row| topic.is_none() || row.extras.topic == topic)
            .collect();
        rows.reverse();
        rows
    }

    /// The user removes kept rows from this device. Returns the other ids,
    /// which are still on Telegram.
    pub fn forget_kept_messages(
        &mut self,
        chat_id: ChatId,
        message_ids: &[MessageId],
    ) -> Vec<MessageId> {
        let (kept, others): (Vec<MessageId>, Vec<MessageId>) = message_ids
            .iter()
            .copied()
            .partition(|id| self.oxi.is_kept(chat_id, *id));
        let keys = || kept.iter().map(|id| (chat_id.0, id.0));
        self.oxi.kept.remove_all(keys(), |_, _| {});
        self.oxi.edits.remove_all(keys(), |_, _| {});
        self.drop_kept_rows(chat_id, &kept);
        others
    }

    /// Take rows whose copies are gone off every view.
    fn drop_kept_rows(&mut self, chat_id: ChatId, kept: &[MessageId]) {
        for id in kept {
            if let Some(history) = self.histories.get_mut(&chat_id.0) {
                history.remove(*id, true);
            }
            for ((topic_chat, _), topic) in self.threads.topic_histories.iter_mut() {
                if *topic_chat == chat_id.0 {
                    topic.remove(*id, true);
                }
            }
        }
        if !kept.is_empty() {
            self.in_every_view(|session| {
                session.thread_remove(chat_id, kept);
                session.saved_remove_messages(chat_id, kept);
            });
            self.revision += 1;
        }
    }

    /// What an earlier run saved is back: it joins what this one kept.
    pub(crate) fn restore_saved(&mut self, saved: Saved) {
        let chats: HashSet<i64> = saved.kept.iter().map(|row| row.chat_id.0).collect();
        let rows = saved.kept.into_iter();
        self.oxi
            .kept
            .prepend(rows.map(|row| ((row.chat_id.0, row.id.0), row)));
        self.oxi.edits.prepend(saved.edits.into_iter());
        for chat_id in chats {
            self.restore_kept_messages(ChatId(chat_id));
        }
        self.restore_kept_in_threads();
        self.revision += 1;
    }

    /// The user removes every kept copy and earlier text of this account.
    pub fn forget_all_kept(&mut self) {
        let mut kept: BTreeMap<i64, Vec<MessageId>> = BTreeMap::new();
        for (chat_id, id) in self.oxi.kept.map.keys() {
            kept.entry(*chat_id).or_default().push(MessageId(*id));
        }
        self.oxi.kept.clear();
        self.oxi.edits.clear();
        for (chat_id, ids) in kept {
            self.drop_kept_rows(ChatId(chat_id), &ids);
        }
        self.revision += 1;
    }

    /// The account signed out: the next one to sign in here keeps nothing
    /// of it.
    pub(crate) fn forget_kept_of_signed_out(&mut self) {
        let clock_ahead = self.oxi.clock_ahead;
        *self.oxi = OxiState {
            clock_ahead,
            ..OxiState::default()
        };
    }

    /// `updateMessageContent` is about to replace a message's content.
    pub(crate) fn keep_edited_version(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        next: &MessageContent,
    ) {
        let key = (chat_id.0, message_id.0);
        if let Some(recent) = self.oxi.recent.map.get(&key)
            && shared_prefs().keep_edits
            && self.loaded_message(chat_id, message_id).is_none()
        {
            let row = recent.clone();
            self.push_version(key, &row, next);
        } else if shared_prefs().keep_edits
            && let Some(row) = self.loaded_message(chat_id, message_id).cloned()
        {
            self.push_version(key, &row, next);
        }
        if let Some(recent) = self.oxi.recent.map.get_mut(&key) {
            recent.content = next.clone();
        }
    }

    fn push_version(&mut self, key: Key, row: &HistoryMessage, next: &MessageContent) {
        if !may_keep(row) || self.is_secret_chat(row.chat_id) {
            return;
        }
        let Some(text) = editable_text(effective_content(&row.content, None)) else {
            return;
        };
        if editable_text(next).as_deref() == Some(text.as_str()) {
            return;
        }
        let date = if row.extras.edit_date > 0 {
            row.extras.edit_date
        } else {
            row.date
        };
        let mut versions = self.oxi.versions(row.chat_id, row.id).to_vec();
        versions.push(EditVersion { text, date });
        if versions.len() > VERSIONS_MAX {
            versions.remove(0);
        }
        self.oxi.edits.insert(key, versions.into());
    }
}

/// Whether the user's request leaves nothing of the chat.
fn clears_whole_chat(purpose: RequestPurpose) -> bool {
    matches!(
        purpose,
        RequestPurpose::DeleteChat
            | RequestPurpose::DeleteChatHistory
            | RequestPurpose::RemoveChatFromList
    )
}

/// Put the kept `rows` that `belongs` picks back into a topic or thread.
fn restore_in<'a>(
    topic: &mut TopicHistory,
    rows: impl Iterator<Item = &'a Arc<HistoryMessage>>,
    belongs: impl Fn(&HistoryMessage) -> bool,
) {
    let window = Window {
        oldest: topic.messages.keys().next().copied().map(MessageId),
        newest: topic.messages.keys().next_back().copied().map(MessageId),
        from_start: topic.loaded_complete(),
        to_end: !topic.has_newer(),
    };
    for row in rows {
        if let Some(loaded) = topic.messages.get_mut(&row.id.0) {
            loaded.extras.deleted_at = row.extras.deleted_at;
        } else if belongs(row) && window.covers(row.id) {
            topic.messages.insert(row.id.0, HistoryMessage::clone(row));
        }
    }
}

/// The run of a chat's history that is loaded.
struct Window {
    oldest: Option<MessageId>,
    newest: Option<MessageId>,
    from_start: bool,
    to_end: bool,
}

impl Window {
    fn covers(&self, id: MessageId) -> bool {
        match (self.oldest, self.newest) {
            (Some(oldest), Some(newest)) => {
                (self.from_start || id.0 > oldest.0) && (self.to_end || id.0 < newest.0)
            }
            // Nothing loaded says where the row belongs, unless the whole
            // chat is known to be empty.
            _ => self.from_start,
        }
    }
}

#[cfg(test)]
#[path = "kept_tests.rs"]
mod tests;
