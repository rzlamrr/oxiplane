//! Connect driver: forwarding by sending again (`crate::oxi::resend`), and
//! Repeat Message.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ids::{FileId, TopicId};
use crate::oxi::resend::{
    self, Announce, Job, Part, Stage, Style, Target, Uploads, input_content, on_disk,
};
use crate::state::{ForwardResult, HistoryMessage};
use crate::telegram::envelope::MessageReplyTo;
use crate::telegram::requests::{
    input_message_copy, send_built_content, with_message_send_options,
};
use std::sync::mpsc::TryRecvError;

/// How Repeat Message sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatAs {
    /// With the original sender's name.
    Forward,
    /// As the user's own message, answering what the original answered.
    Copy,
}

impl<S: JsonSender> ConnectDriver<S> {
    /// Take over a forward of messages Telegram would refuse to forward.
    /// `None` leaves it to `forwardMessages`.
    pub(super) fn resend_forward(
        &mut self,
        dest: ChatId,
        draft: &ForwardDraft,
        options: &SendOptions,
    ) -> Option<Result<RequestId, ConnectSendError>> {
        let messages: Vec<HistoryMessage> = draft
            .message_ids
            .iter()
            .filter_map(|id| self.session.loaded_message(draft.from_chat_id, *id))
            .cloned()
            .collect();
        if messages.len() != draft.message_ids.len()
            || messages.iter().any(|m| m.pending() || m.id.0 <= 0)
            || !messages
                .iter()
                .any(|m| resend::needs_copy(&self.session, m) && resend::can_copy(&self.session, m))
        {
            return None;
        }
        let target = Target {
            chat: dest,
            place: SendPlace {
                topic: draft.topic_id.map(TopicId::forum),
                thread: None,
            },
            reply: None,
            options: *options,
            announce: Announce::Forward,
        };
        let style = Style {
            hide_sender: draft.send_copy,
            remove_caption: draft.remove_caption && draft.send_copy,
            strip_quotes: self.session.is_secret_chat(dest),
        };
        Some(self.begin_resend(&messages, draft.from_topic, target, style))
    }

    /// Queue the job and ask for its files. The id returned stands for the
    /// job; no request answers it.
    fn begin_resend(
        &mut self,
        messages: &[HistoryMessage],
        from_topic: TopicId,
        target: Target,
        style: Style,
    ) -> Result<RequestId, ConnectSendError> {
        let Some(from_chat) = messages.first().map(|message| message.chat_id) else {
            return Err(ConnectSendError::InvalidRequest);
        };
        let parts = resend::parts(&self.session, messages);
        if parts.is_empty() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let files = resend::files(&parts);
        for source in &files {
            self.fetch_for_resend(source.file)?;
        }
        let extra = self
            .session
            .request(RequestPurpose::ForwardMessages, Some(target.chat));
        self.session.requests.take(extra);
        let requested = messages.len();
        self.session.messages.forwards.resends.push(|id| Job {
            id,
            from_chat,
            from_topic,
            target,
            style,
            parts,
            files,
            requested,
            stage: Stage::Downloads,
        });
        // With every file at hand it goes on at once.
        self.resend_tick();
        Ok(extra)
    }

    fn fetch_for_resend(&mut self, file: FileId) -> Result<(), ConnectSendError> {
        // The user asked for it: an automatic download that stalled before
        // starts over.
        self.session.media.downloads.clear_stalled(file.0);
        self.download_file(file, USER_DOWNLOAD_PRIORITY).map(|_| ())
    }

    /// Move the waiting jobs on. True when one advanced.
    pub(crate) fn resend_tick(&mut self) -> bool {
        if self.session.messages.forwards.resends.is_empty() || !self.chats_path_active() {
            return false;
        }
        let ids: Vec<u64> = self
            .session
            .messages
            .forwards
            .resends
            .jobs()
            .iter()
            .map(|job| job.id)
            .collect();
        let mut advanced = false;
        for id in ids {
            advanced |= self.advance_resend(id);
        }
        advanced
    }

    fn advance_resend(&mut self, id: u64) -> bool {
        let session = &self.session;
        let Some(job) = session
            .messages
            .forwards
            .resends
            .jobs()
            .iter()
            .find(|job| job.id == id)
        else {
            return false;
        };
        match &job.stage {
            Stage::Downloads => {
                let downloads = &session.media.downloads;
                let waits = job.files.iter().any(|source| {
                    on_disk(session, source.file).is_none()
                        && !downloads.gave_up(source.file.0, &session.media.files)
                });
                if waits {
                    return false;
                }
                let ready: Vec<_> = job
                    .files
                    .iter()
                    .filter_map(|source| Some((source.clone(), on_disk(session, source.file)?)))
                    .collect();
                if ready.is_empty() {
                    self.finish_resend(id, &Uploads::new());
                    return true;
                }
                let (made, receiver) = std::sync::mpsc::channel();
                let spawned = crate::thread_guard::spawn_guarded("quill-resend", move || {
                    // The job may have been cancelled: nobody listens then.
                    let _ = made.send(resend::make_uploads(ready));
                });
                if spawned.is_err() {
                    self.finish_resend(id, &Uploads::new());
                } else if let Some(job) = self.session.messages.forwards.resends.job_mut(id) {
                    job.stage = Stage::Copies(receiver);
                }
                true
            }
            Stage::Copies(receiver) => {
                let uploads = match receiver.try_recv() {
                    Ok(uploads) => uploads,
                    Err(TryRecvError::Empty) => return false,
                    Err(TryRecvError::Disconnected) => Uploads::new(),
                };
                self.finish_resend(id, &uploads);
                true
            }
        }
    }

    /// Send everything the job holds, in order, and say how it went.
    fn finish_resend(&mut self, id: u64, uploads: &Uploads) {
        let Some(mut job) = self.session.messages.forwards.resends.take(id) else {
            return;
        };
        let mut sent: Vec<MessageId> = Vec::new();
        for part in std::mem::take(&mut job.parts) {
            let gone = match part {
                Part::Forward(ids) => self.forward_part(&job, ids),
                Part::Copy(messages) => self.copy_part(&mut job, &messages, uploads),
            };
            sent.extend(gone);
        }
        let failed = sent.len() < job.requested;
        if job.target.announce == Announce::FailureOnly && !failed {
            return;
        }
        let chat = job.target.chat;
        let dest_title = self
            .session
            .chats
            .get(&chat.0)
            .map(|chat| chat.title.clone())
            .unwrap_or_default();
        self.session.messages.forwards.push_result(ForwardResult {
            dest_chat_id: chat,
            dest_title,
            from_chat_id: job.from_chat,
            from_topic: job.from_topic,
            requested: job.requested,
            forwarded_ids: sent,
        });
    }

    fn forward_part(&mut self, job: &Job, ids: Vec<MessageId>) -> Vec<MessageId> {
        let target = &job.target;
        // Answered with `messages` like an album; the job tells the outcome.
        let extra = self
            .session
            .request(RequestPurpose::SendMessageAlbum, Some(target.chat));
        let json = forward_messages_to_topic(
            extra,
            (
                target.chat,
                target.place.topic.and_then(TopicId::forum_topic_id),
            ),
            job.from_chat,
            &ids,
            job.style.hide_sender,
            job.style.remove_caption,
            &target.options,
        );
        let json = self.silenced(target.chat, json);
        if self.send_tool_request(extra, &json) {
            ids
        } else {
            Vec::new()
        }
    }

    fn copy_part(
        &mut self,
        job: &mut Job,
        messages: &[HistoryMessage],
        uploads: &Uploads,
    ) -> Vec<MessageId> {
        let (ids, mut contents): (Vec<MessageId>, Vec<_>) = messages
            .iter()
            .filter_map(|message| Some((message.id, input_content(message, uploads, job.style)?)))
            .unzip();
        // The first message that goes out carries the reply.
        let reply = if contents.is_empty() {
            None
        } else {
            job.target.reply.take()
        };
        let target = &job.target;
        let sent = if contents.len() > 1 {
            let extra = self
                .session
                .request(RequestPurpose::SendMessageAlbum, Some(target.chat));
            let json = send_message_album(extra, target.chat, target.place.topic, reply, contents);
            let json = with_message_send_options(json, &target.options, false);
            let json = self.place_routed(target.chat, &target.place, json);
            self.send_tool_request(extra, &json)
        } else if let Some(content) = contents.pop() {
            self.send_tool_content(target, reply.as_ref(), content)
        } else {
            false
        };
        if sent { ids } else { Vec::new() }
    }

    fn send_tool_content(
        &mut self,
        target: &Target,
        reply: Option<&SendReply>,
        content: serde_json::Value,
    ) -> bool {
        let extra = self
            .session
            .request(RequestPurpose::SendMessage, Some(target.chat));
        let json = send_built_content(
            extra,
            target.chat,
            target.place.topic,
            reply,
            &target.options,
            content,
        );
        let json = self.place_routed(target.chat, &target.place, json);
        self.send_tool_request(extra, &json)
    }

    fn send_tool_request(&mut self, extra: RequestId, json: &str) -> bool {
        let sent = self.sender.send_json(json).is_ok();
        if !sent {
            self.session.requests.take(extra);
        }
        sent
    }

    /// The user gave up on job `id`: nothing of it was sent, and downloads
    /// only it wanted stop.
    pub fn cancel_resend(&mut self, id: u64) {
        let Some(job) = self.session.messages.forwards.resends.take(id) else {
            return;
        };
        for source in &job.files {
            let wanted = self.session.messages.forwards.resends.needs(source.file);
            if !wanted && on_disk(&self.session, source.file).is_none() {
                let _ = self.cancel_download(source.file);
            }
        }
    }

    /// Repeat Message: send `ids` of `chat_id` to the same place again. In a
    /// comment thread, and in a channel's direct messages, only a copy can
    /// land there.
    pub fn repeat_messages(
        &mut self,
        chat_id: ChatId,
        ids: &[MessageId],
        how: RepeatAs,
    ) -> Result<(), ConnectSendError> {
        if !self.chats_path_active() || ids.is_empty() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let place = self.send_place(chat_id);
        let messages: Vec<HistoryMessage> = ids
            .iter()
            .filter_map(|id| self.session.loaded_message(chat_id, *id))
            .cloned()
            .collect();
        if messages.len() != ids.len() || self.place_is_closed(chat_id, &place) {
            return Err(ConnectSendError::InvalidRequest);
        }
        let copy = how == RepeatAs::Copy
            || place.thread.is_some()
            || self.session.is_direct_messages_admin(chat_id);
        let resend = messages
            .iter()
            .any(|message| resend::needs_copy(&self.session, message));
        let target = Target {
            chat: chat_id,
            place,
            reply: messages
                .first()
                .filter(|_| copy)
                .and_then(|message| answered_in(chat_id, message)),
            options: SendOptions::default(),
            announce: Announce::FailureOnly,
        };
        if resend {
            let from_topic = place.topic.unwrap_or_default();
            return self
                .begin_resend(&messages, from_topic, target, Style::default())
                .map(|_| ());
        }
        let sent = if copy {
            let mut reply = target.reply.clone();
            let mut all = true;
            for id in ids {
                let content = input_message_copy(chat_id, *id);
                all &= self.send_tool_content(&target, reply.take().as_ref(), content);
            }
            all
        } else {
            let extra = self
                .session
                .request(RequestPurpose::SendMessageAlbum, Some(chat_id));
            let topic = place.topic.and_then(TopicId::forum_topic_id);
            let json = forward_messages_to_topic(
                extra,
                (chat_id, topic),
                chat_id,
                ids,
                false,
                false,
                &target.options,
            );
            let json = self.silenced(chat_id, json);
            self.send_tool_request(extra, &json)
        };
        if sent {
            Ok(())
        } else {
            Err(ConnectSendError::InvalidRequest)
        }
    }
}

/// The message `message` answers, when it is in the same chat.
fn answered_in(chat_id: ChatId, message: &HistoryMessage) -> Option<SendReply> {
    let Some(MessageReplyTo::Message(reply)) = &message.reply_to else {
        return None;
    };
    let here = reply.chat_id == chat_id || reply.chat_id.0 == 0;
    (here && reply.message_id.0 > 0).then(|| SendReply {
        message_id: reply.message_id,
        quote: None,
        source_chat: None,
        item: Default::default(),
    })
}
