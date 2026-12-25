//! Connect driver: translations by a provider other than Telegram
//! (`translate::external`). They are registered as the same pending
//! translations as TDLib's and end through the same
//! `Session::finish_translation`; only who is asked differs.
use super::*;
use crate::ids::{ChatId, ChatMessage, MessageId, RequestId};
use crate::state::{TranslateTarget, Translation};
use crate::telegram::envelope::{MessageContent, effective_content};
use crate::translate::external::TranslateProvider;
use crate::translate::external::queue::{Job, JobText, TranslateQueue};
use crate::translate::{TranslationTone, translatable_content};
use std::collections::HashSet;

/// The chosen provider and the jobs it was given.
#[derive(Default)]
pub(crate) struct ExternalTranslate {
    provider: TranslateProvider,
    queue: TranslateQueue,
    /// Rich messages TDLib gave a part of: asked for once whole.
    partial: Vec<PartialRich>,
}

/// A pending translation of a rich message whose blocks are not all here.
struct PartialRich {
    request: RequestId,
    message: ChatMessage,
    to: String,
}

impl<S: JsonSender> ConnectDriver<S> {
    /// Translate with `provider` from now on. A change drops the messages'
    /// translations, so what is shown translated is asked for again; true
    /// then.
    pub fn set_translate_provider(&mut self, provider: TranslateProvider) -> bool {
        if self.external_translate.provider == provider {
            return false;
        }
        self.external_translate.provider = provider;
        self.session.forget_all_message_translations();
        // Now, not at the next poll: the old provider gets no more text.
        self.drop_unwanted_external();
        true
    }

    pub(super) fn translates_externally(&self) -> bool {
        self.external_translate.provider.is_external()
    }

    /// Ask the provider for a loaded message's text, caption or rich blocks.
    pub(super) fn ask_external_message(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        to_language: &str,
    ) -> Result<RequestId, ConnectSendError> {
        let message = self
            .session
            .loaded_message(chat_id, message_id)
            .ok_or(ConnectSendError::InvalidRequest)?;
        let content = effective_content(&message.content, message.ephemeral.as_ref());
        let (chat, id) = (chat_id.0, message_id.0);
        let (text, target) = if let MessageContent::RichMessage(rich) = content {
            let target = TranslateTarget::RichMessage {
                chat_id: chat,
                message_id: id,
                tone: TranslationTone::Neutral,
            };
            if !rich.is_full {
                return self.ask_external_when_whole(target, chat_id, message_id, to_language);
            }
            (JobText::Rich(rich.clone()), target)
        } else {
            let (text, _) =
                translatable_content(content).ok_or(ConnectSendError::InvalidRequest)?;
            let target = TranslateTarget::Message {
                chat_id: chat,
                message_id: id,
            };
            (JobText::Plain(text.to_string()), target)
        };
        Ok(self.ask_external(target, text, to_language, Some(chat_id)))
    }

    /// Load the rest of a rich message first; the poll sends it then. The
    /// provider would translate the part, and it would pass for the whole.
    fn ask_external_when_whole(
        &mut self,
        target: TranslateTarget,
        chat_id: ChatId,
        message_id: MessageId,
        to_language: &str,
    ) -> Result<RequestId, ConnectSendError> {
        let request = self
            .session
            .begin_translation(target, to_language, Some(chat_id));
        if !self.session.full_rich_loading(chat_id, message_id)
            && let Err(err) = self.fetch_full_rich_message(chat_id, message_id)
        {
            self.session.abandon_translation(request);
            return Err(err);
        }
        self.external_translate.partial.push(PartialRich {
            request,
            message: ChatMessage::new(chat_id, message_id),
            to: to_language.to_string(),
        });
        Ok(request)
    }

    /// Send the rich messages that are whole by now; one whose load failed
    /// fails too. True when one did.
    fn send_loaded_rich(&mut self) -> bool {
        let mut failed = false;
        for partial in std::mem::take(&mut self.external_translate.partial) {
            let ChatMessage { chat, message } = partial.message;
            let whole = self.session.loaded_message(chat, message).and_then(|m| {
                match effective_content(&m.content, m.ephemeral.as_ref()) {
                    MessageContent::RichMessage(rich) if rich.is_full => Some(rich.clone()),
                    _ => None,
                }
            });
            if let Some(rich) = whole {
                self.push_external(partial.request, JobText::Rich(rich), &partial.to);
            } else if self.session.full_rich_loading(chat, message) {
                self.external_translate.partial.push(partial);
            } else {
                self.session.requests.take(partial.request);
                self.session
                    .finish_translation(partial.request, Translation::failed("partial"));
                failed = true;
            }
        }
        failed
    }

    /// Ask the provider for a selection.
    pub(super) fn ask_external_text(&mut self, text: &str, to_language: &str) -> RequestId {
        let text = JobText::Plain(text.to_string());
        self.ask_external(TranslateTarget::Text, text, to_language, None)
    }

    fn ask_external(
        &mut self,
        target: TranslateTarget,
        text: JobText,
        to_language: &str,
        chat_id: Option<ChatId>,
    ) -> RequestId {
        let request = self.session.begin_translation(target, to_language, chat_id);
        self.push_external(request, text, to_language);
        request
    }

    fn push_external(&mut self, request: RequestId, text: JobText, to_language: &str) {
        self.external_translate.queue.push(Job {
            request,
            provider: self.external_translate.provider,
            to: to_language.to_string(),
            text,
        });
    }

    /// Per-poll: settle what the provider answered, drop the jobs nobody
    /// waits for any more, and send what was waiting for its text. True when
    /// a translation ended.
    pub(super) fn external_translate_tick(&mut self) -> bool {
        let answers = self.external_translate.queue.take_answers();
        let mut ended = !answers.is_empty();
        for (request, translation) in answers {
            self.session.requests.take(request);
            self.session.finish_translation(request, translation);
        }
        self.drop_unwanted_external();
        ended |= self.send_loaded_rich();
        ended
    }

    /// Drop the jobs nobody waits for any more (an edited message, a closed
    /// box, another provider) before more of their text is sent.
    fn drop_unwanted_external(&mut self) {
        let waiting: HashSet<RequestId> = self
            .session
            .messages
            .translate
            .pending_requests()
            .filter(|request| self.session.requests.get(*request).is_some())
            .collect();
        let external = &mut self.external_translate;
        let mut dropped = external
            .queue
            .keep_only(|request| waiting.contains(&request));
        external.partial.retain(|partial| {
            let keep = waiting.contains(&partial.request);
            if !keep {
                dropped.push(partial.request);
            }
            keep
        });
        for request in dropped {
            self.session.requests.take(request);
        }
    }

    #[cfg(test)]
    pub(super) fn external_translate_queue(&mut self) -> &mut TranslateQueue {
        &mut self.external_translate.queue
    }
}
