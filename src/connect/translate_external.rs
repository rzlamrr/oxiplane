//! Connect driver: translations by a provider other than Telegram
//! (`translate::external`). They are registered as the same pending
//! translations as TDLib's and end through the same
//! `Session::finish_translation`; only who is asked differs.
use super::*;
use crate::ids::{ChatId, MessageId, RequestId};
use crate::state::TranslateTarget;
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
        self.external_translate.queue.push(Job {
            request,
            provider: self.external_translate.provider,
            to: to_language.to_string(),
            text,
        });
        request
    }

    /// Per-poll: settle what the provider answered, and drop the jobs
    /// nobody waits for any more (an edited message, a closed box, another
    /// provider) before their text is sent. True when an answer came.
    pub(super) fn external_translate_tick(&mut self) -> bool {
        let queue = &self.external_translate.queue;
        let answers = queue.take_answers();
        let waiting: HashSet<RequestId> = self
            .session
            .messages
            .translate
            .pending_requests()
            .filter(|request| self.session.requests.get(*request).is_some())
            .collect();
        let dropped = queue.keep_only(|request| waiting.contains(&request));
        for request in dropped {
            self.session.requests.take(request);
        }
        let answered = !answers.is_empty();
        for (request, translation) in answers {
            self.session.requests.take(request);
            self.session.finish_translation(request, translation);
        }
        answered
    }

    #[cfg(test)]
    pub(super) fn external_translate_queue(&mut self) -> &mut TranslateQueue {
        &mut self.external_translate.queue
    }
}
