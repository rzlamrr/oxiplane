//! Message filters on a session: which messages, previews and senders the
//! user's rules hide (`crate::oxi::filters`). Hidden messages stay
//! loaded; the views leave them out.
use super::*;
use crate::oxi::filters::state::{Provenance, forward_author, sender_dialog};
use crate::oxi::filters::{Engine, FilterText, dialog_id};

/// What the chat list keeps of a last message to filter it again when the
/// rules change.
#[derive(Debug, Clone)]
pub struct PreviewFilter {
    from: Provenance,
    text: FilterText,
    hidden: bool,
}

impl ChatSummary {
    /// The last message, unless a message filter hides it.
    pub(crate) fn shown_last(&self) -> Option<&LastPreview> {
        self.last.as_ref().filter(|_| !self.last_hidden())
    }

    /// The last message is hidden by a message filter: the row keeps its
    /// place and date and shows no text.
    pub fn last_hidden(&self) -> bool {
        self.last
            .as_ref()
            .and_then(|last| last.filter.as_ref())
            .is_some_and(PreviewFilter::is_hidden)
    }
}

impl PreviewFilter {
    /// Whether the row leaves the last message's text out.
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }
}

fn history_provenance(message: &HistoryMessage) -> Provenance {
    Provenance {
        sender: message.sender,
        is_outgoing: message.is_outgoing,
        forwarded_from: message
            .forward_info
            .as_ref()
            .and_then(|info| forward_author(&info.origin)),
        via_bot_user_id: message.extras.via_bot_user_id,
    }
}

fn parsed_provenance(message: &ParsedMessage) -> Provenance {
    Provenance {
        sender: message.sender,
        is_outgoing: message.is_outgoing,
        forwarded_from: message
            .forward_info
            .as_ref()
            .and_then(|info| forward_author(&info.origin)),
        via_bot_user_id: message.extras.via_bot_user_id,
    }
}

impl Session {
    /// The id the rules use for `chat_id`: a secret chat goes by its
    /// user's.
    pub fn filter_dialog(&self, chat_id: ChatId) -> i64 {
        match self.chats.get(&chat_id.0).map(|chat| &chat.kind) {
            Some(ChatKind::Secret { user_id, .. }) => user_id.0,
            _ => dialog_id(chat_id),
        }
    }

    fn is_broadcast(&self, chat_id: ChatId) -> bool {
        matches!(
            self.chats.get(&chat_id.0).map(|chat| &chat.kind),
            Some(ChatKind::Supergroup {
                is_channel: true,
                ..
            })
        )
    }

    /// The user changed the rules, here or in another account.
    pub fn set_message_filters(&mut self, engine: Arc<Engine>) {
        self.filters.set_engine(engine);
        self.refresh_filtered_previews(|_| true);
    }

    /// "Show hidden" / "Hide" in a chat's menu.
    pub fn show_hidden_messages(&mut self, chat_id: ChatId, show: bool) {
        self.filters.set_shows_hidden(chat_id, show);
        self.chat_filtering_changed(chat_id);
    }

    /// "Hide Message" in a message's menu, and the way back. Hiding one ends
    /// the chat's "Show hidden", or nothing would seem to happen.
    pub fn hide_messages(&mut self, chat_id: ChatId, ids: &[MessageId], hide: bool) {
        self.filters.set_hidden_by_hand(chat_id, ids, hide);
        if hide {
            self.filters.set_shows_hidden(chat_id, false);
        }
        self.chat_filtering_changed(chat_id);
    }

    /// TDLib said whether `user_id` is blocked.
    pub(crate) fn note_user_blocked(&mut self, user_id: i64, blocked: bool) {
        if self.filters.note_blocked(user_id, blocked) {
            self.refresh_filtered_previews(|from| from.names_user(user_id));
        }
    }

    /// The block list request of the Privacy page or a profile went
    /// through.
    pub(crate) fn block_list_answered(&mut self, pending: &PendingRequest) {
        if let RequestPurpose::Settings(SettingsPurpose::SetSenderBlockList { user_id, block }) =
            pending.purpose
        {
            self.note_user_blocked(user_id, block);
        }
        self.settings.block_note.settled(pending.id);
        self.settings.block_change_landed(Some(pending.id));
    }

    /// A user-scoped block or unblock went through: the profile says so.
    pub(crate) fn user_block_answered(&mut self, user_id: i64, block: bool) {
        self.note_user_blocked(user_id, block);
        if let Some(info) = self.users_state.user_full_infos.get_mut(&user_id) {
            info.blocked = block;
        }
    }

    /// A page of the block list came.
    pub(crate) fn note_blocked_page(&mut self, user_ids: &[i64]) {
        let news: Vec<i64> = user_ids
            .iter()
            .copied()
            .filter(|user_id| self.filters.note_blocked(*user_id, true))
            .collect();
        if !news.is_empty() {
            self.refresh_filtered_previews(|from| news.iter().any(|id| from.names_user(*id)));
        }
    }

    /// `updateNewChat` and `updateChatBlockList` name a chat; blocking a
    /// person is their private chat's.
    pub(crate) fn note_chat_blocked(&mut self, chat_id: ChatId, blocked: bool) {
        if let Some(user_id) = self.private_chat_user_id(chat_id) {
            self.note_user_blocked(user_id, blocked);
        }
    }

    fn filter_text(&self, message: &HistoryMessage) -> FilterText {
        let content = effective_content(&message.content, message.ephemeral.as_ref());
        let service = self
            .service_text_for(
                message.chat_id,
                content,
                message.sender,
                message.is_outgoing,
            )
            .map(|text| text.plain());
        FilterText::new(content, message.reply_markup.as_ref(), service)
    }

    /// Whether the rules hide `message`, whatever the chat shows for now.
    /// `list` holds the rest of its album, which hides as one.
    fn message_matches(&self, message: &HistoryMessage, list: Option<&HistoryMessages>) -> bool {
        if !self.filters.is_on() || message.is_outgoing {
            return false;
        }
        let dialog = self.filter_dialog(message.chat_id);
        if self
            .filters
            .hides_provenance(dialog, &history_provenance(message))
        {
            return true;
        }
        let engine = self.filters.engine();
        if !engine.has_patterns_for(dialog, self.is_broadcast(message.chat_id)) {
            return false;
        }
        let album = list
            .filter(|_| message.media_album_id != 0)
            .map(|list| album_members(list, message))
            .filter(|members| members.len() > 1);
        match album {
            Some(members) => {
                let texts: Vec<_> = members
                    .into_iter()
                    .map(|member| self.filter_text(member))
                    .collect();
                engine.hides_text(dialog, &FilterText::album(&texts))
            }
            None => engine.hides_text(dialog, self.filter_text(message).single()),
        }
    }

    /// Whether the views leave `message` out. `list`: the messages it is
    /// shown among.
    pub fn message_hidden(&self, message: &HistoryMessage, list: Option<&HistoryMessages>) -> bool {
        self.filters.may_hide()
            && !self.filters.shows_hidden(message.chat_id)
            && (self.filters.hidden_by_hand(message.chat_id, message.id)
                || self.message_matches(message, list))
    }

    /// Whether `sender`'s activity in `chat_id` (typing) is left out.
    pub fn sender_hidden(&self, chat_id: ChatId, sender: MessageSender) -> bool {
        !self.filters.shows_hidden(chat_id)
            && sender_dialog(sender) != self.filter_dialog(chat_id)
            && self.filters.hides_sender(chat_id, sender)
    }

    /// A last message as the chat list filters it.
    pub(crate) fn preview_filter(
        &self,
        message: &ParsedMessage,
        service: Option<String>,
    ) -> PreviewFilter {
        let content = effective_content(&message.content, message.ephemeral.as_ref());
        let mut filter = PreviewFilter {
            from: parsed_provenance(message),
            text: FilterText::new(content, message.reply_markup.as_ref(), service),
            hidden: false,
        };
        filter.hidden = self.preview_hidden(message.chat_id, message.id, &filter);
        filter
    }

    /// Whether a message just received is hidden: it raises no
    /// notification.
    pub(crate) fn parsed_hidden(&self, message: &ParsedMessage) -> bool {
        self.filters.is_on() && {
            let service = self
                .service_text_for(
                    message.chat_id,
                    effective_content(&message.content, message.ephemeral.as_ref()),
                    message.sender,
                    message.is_outgoing,
                )
                .map(|text| text.plain());
            self.preview_filter(message, service).hidden
        }
    }

    fn preview_hidden(&self, chat_id: ChatId, id: MessageId, filter: &PreviewFilter) -> bool {
        #[cfg(test)]
        tests::count_evaluation();
        if self.filters.shows_hidden(chat_id) {
            return false;
        }
        if self.filters.hidden_by_hand(chat_id, id) {
            return true;
        }
        if !self.filters.is_on() || filter.from.is_outgoing {
            return false;
        }
        // Loaded, it is judged with its album, as its row is.
        if let Some(list) = self.histories.get(&chat_id.0).map(|h| &h.messages)
            && let Some(message) = list.get(&id.0).filter(|m| m.media_album_id != 0)
        {
            return self.message_hidden(message, Some(list));
        }
        let dialog = self.filter_dialog(chat_id);
        let engine = self.filters.engine();
        self.filters.hides_provenance(dialog, &filter.from)
            || (engine.has_patterns_for(dialog, self.is_broadcast(chat_id))
                && engine.hides_text(dialog, filter.text.single()))
    }

    /// The chat's last message was edited to `content`.
    pub(crate) fn refilter_edited_preview(&mut self, chat_id: ChatId, content: &MessageContent) {
        let Some(filter) = self.preview_filter_mut(chat_id) else {
            return;
        };
        filter.text.edited(content);
        self.refresh_preview(chat_id);
    }

    fn preview_filter_mut(&mut self, chat_id: ChatId) -> Option<&mut PreviewFilter> {
        self.chats
            .get_mut(&chat_id.0)?
            .last
            .as_mut()?
            .filter
            .as_mut()
    }

    /// Judge one chat's last message again, in place: its filter text can
    /// be long and is never copied.
    fn refresh_preview(&mut self, chat_id: ChatId) {
        let judged = self
            .chats
            .get(&chat_id.0)
            .and_then(|chat| chat.last.as_ref())
            .and_then(|last| {
                let filter = last.filter.as_ref()?;
                Some(self.preview_hidden(chat_id, last.message.id, filter))
            });
        if let Some(hidden) = judged
            && let Some(filter) = self.preview_filter_mut(chat_id)
        {
            filter.hidden = hidden;
        }
    }

    /// The album of the chat's last message, when that message is loaded.
    fn last_album_id(&self, chat_id: ChatId) -> Option<i64> {
        let last = self.chats.get(&chat_id.0)?.last_message()?;
        let list = &self.histories.get(&chat_id.0)?.messages;
        Some(list.get(&last.id.0)?.media_album_id).filter(|album| *album != 0)
    }

    /// Loaded messages of `chat_id` changed: an album hides as one, so its
    /// other items can decide about the last message. `album` names the one
    /// that changed, when that is known.
    pub(crate) fn album_items_changed(&mut self, chat_id: ChatId, album: Option<i64>) {
        let Some(last) = self.last_album_id(chat_id) else {
            return;
        };
        if album.is_none_or(|album| album == last) {
            self.refresh_preview(chat_id);
        }
    }

    /// What `chat_id` alone hides changed. No other chat's preview depends
    /// on it. The revision moves even without a preview: the chat's rows
    /// changed.
    fn chat_filtering_changed(&mut self, chat_id: ChatId) {
        self.refresh_preview(chat_id);
        self.revision = self.revision.wrapping_add(1);
    }

    /// The rules or a sender changed, which any chat may show: judge again
    /// the last messages that come from someone `concerned`.
    fn refresh_filtered_previews(&mut self, concerned: impl Fn(&Provenance) -> bool) {
        let chats: Vec<ChatId> = self
            .chats
            .values()
            .filter(|chat| {
                let filter = chat.last.as_ref().and_then(|last| last.filter.as_ref());
                filter.is_some_and(|filter| concerned(&filter.from))
            })
            .map(|chat| chat.id)
            .collect();
        for chat_id in chats {
            self.refresh_preview(chat_id);
        }
        self.revision = self.revision.wrapping_add(1);
    }
}

/// The loaded messages of `message`'s album, itself included: an album's
/// messages stand next to each other.
fn album_members<'a>(
    list: &'a HistoryMessages,
    message: &'a HistoryMessage,
) -> Vec<&'a HistoryMessage> {
    let same = |other: &&HistoryMessage| other.media_album_id == message.media_album_id;
    let id = message.id.0;
    let mut members: Vec<&HistoryMessage> = list
        .range(..id)
        .rev()
        .map(|(_, other)| other)
        .take_while(same)
        .collect();
    members.reverse();
    members.push(message);
    members.extend(
        list.range(id.saturating_add(1)..)
            .map(|(_, other)| other)
            .take_while(same),
    );
    members
}

#[cfg(test)]
#[path = "session_filters_tests.rs"]
mod tests;
