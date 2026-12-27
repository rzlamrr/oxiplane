//! The deleted messages and earlier texts an account keeps, on disk.
//!
//! One file per account (`accounts/<id>/kept-messages.bin`), encrypted with
//! a key derived from the account's database key (`crate::sealed`). The
//! driver reads it once the account is known and writes it again a moment
//! after something changed (`crate::connect::kept_store`).
//!
//! A row is saved as its words: TDLib numbers files anew at each start and
//! no longer knows a deleted message, so a photo or a voice note comes back
//! as what it was and its caption. What must not outlive its deletion
//! (secret chats, timers) never becomes a kept row, so it never gets here.
//!
//! The file is one JSON value per line, so a line another version wrote in
//! a way this one can't read costs only that line.
use super::kept::{EditVersion, OxiState, Saved};
use crate::ids::{ChatId, MessageId};
use crate::lang::{keys, tr};
use crate::platform::DatabaseKey;
use crate::sealed::Sealer;
use crate::settings::AccountPaths;
use crate::state::{HistoryMessage, SendState};
use crate::telegram::envelope::{
    MessageContent, MessageExtras, MessageForwardInfo, MessageOrigin, MessageReplyTo,
    MessageSender, MessageTopic, ReplyToMessage, TextContent, effective_content,
};
use crate::text::{TextEntity, TextEntityKind};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const FILE: &str = "kept-messages.bin";
const MAGIC: &[u8; 4] = b"OXK1";
const CONTEXT: &[u8] = b"oxi-kept-messages-v1";
/// The newest copies are saved up to this many bytes of lines.
const SAVED_MAX: usize = 8 << 20;
/// A larger file is not Oxiplane's.
const FILE_MAX: u64 = 2 * SAVED_MAX as u64;

/// Where one account's copies live, and the key that seals them.
#[derive(Clone)]
pub(crate) struct KeptFile {
    path: PathBuf,
    sealer: Sealer,
}

impl KeptFile {
    pub(crate) fn new(paths: &AccountPaths, database_key: &DatabaseKey) -> Self {
        Self {
            path: paths.root.join(FILE),
            sealer: Sealer::new(database_key, MAGIC, CONTEXT),
        }
    }

    /// What was saved; nothing when there is no file, or one that is damaged
    /// or sealed with another key. `Err`: the file is there and could not be
    /// read, so it must not be written over.
    pub(crate) fn read(&self) -> std::io::Result<Saved> {
        if std::fs::metadata(&self.path).is_ok_and(|file| file.len() > FILE_MAX) {
            return Ok(Saved::default());
        }
        match crate::settings::read_with_pending(&self.path) {
            Ok(sealed) => Ok(self
                .sealer
                .open(&sealed)
                .map(|plain| parse(&plain))
                .unwrap_or_default()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Saved::default()),
            Err(err) => Err(err),
        }
    }

    /// Queue what `state` keeps for the settings writer; no file is left
    /// when it keeps nothing.
    pub(crate) fn write(&self, state: &OxiState) {
        let lines = lines(state);
        if lines.is_empty() {
            remove(&self.path);
        } else if let Some(sealed) = self.sealer.seal(lines.as_bytes()) {
            crate::settings::write_bytes_deferred(&self.path, sealed);
        }
    }

    pub(crate) fn remove(&self) {
        remove(&self.path);
    }
}

fn remove(path: &Path) {
    // A write still queued would bring the file back.
    let _closed = crate::settings::close_deferred_writes_under(path);
    let _ = std::fs::remove_file(path);
}

/// The account logged out or was removed.
pub(crate) fn forget(account_root: &Path) {
    remove(&account_root.join(FILE));
}

pub(crate) fn exists(account_root: &Path) -> bool {
    account_root.join(FILE).exists()
}

/// The user stopped saving: every account's file goes, whether or not the
/// account is open now.
pub fn forget_all(app_root: &Path) {
    let Ok(accounts) = std::fs::read_dir(app_root.join("accounts")) else {
        return;
    };
    for account in accounts.flatten() {
        forget(&account.path());
    }
}

#[derive(Serialize, Deserialize)]
enum Line {
    Deleted(Box<Row>),
    Edited {
        chat: ChatId,
        id: MessageId,
        versions: Vec<EditVersion>,
    },
}

#[derive(Serialize, Deserialize)]
struct Row {
    chat: ChatId,
    id: MessageId,
    date: i32,
    deleted: i32,
    text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    entities: Vec<TextEntity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sender: Option<MessageSender>,
    #[serde(default)]
    outgoing: bool,
    #[serde(default)]
    edited: i32,
    #[serde(default)]
    via_bot: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    signature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    topic: Option<MessageTopic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    forward: Option<MessageForwardInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reply: Option<Reply>,
}

#[derive(Serialize, Deserialize)]
enum Reply {
    Message {
        chat: ChatId,
        message: MessageId,
        quote: Option<String>,
        quote_entities: Vec<TextEntity>,
        preview: Option<String>,
        origin: Option<MessageOrigin>,
        origin_date: i32,
    },
    Story {
        chat: ChatId,
        story: i32,
    },
}

impl Reply {
    fn of(reply: &MessageReplyTo) -> Self {
        match reply {
            MessageReplyTo::Message(to) => Self::Message {
                chat: to.chat_id,
                message: to.message_id,
                quote: to.quote_text.clone(),
                quote_entities: to.quote_entities.clone(),
                preview: to
                    .content_preview
                    .clone()
                    .or_else(|| to.content.as_ref().map(|content| content.preview())),
                origin: to.origin.clone(),
                origin_date: to.origin_send_date,
            },
            MessageReplyTo::Story {
                poster_chat_id,
                story_id,
            } => Self::Story {
                chat: *poster_chat_id,
                story: *story_id,
            },
        }
    }

    fn restored(self) -> MessageReplyTo {
        match self {
            Self::Message {
                chat,
                message,
                quote,
                quote_entities,
                preview,
                origin,
                origin_date,
            } => MessageReplyTo::Message(ReplyToMessage {
                chat_id: chat,
                message_id: message,
                quote_entities: covered(quote.as_deref().unwrap_or_default(), quote_entities),
                quote_text: quote,
                content_preview: preview,
                origin,
                origin_send_date: origin_date,
                content: None,
            }),
            Self::Story { chat, story } => MessageReplyTo::Story {
                poster_chat_id: chat,
                story_id: story,
            },
        }
    }
}

impl Row {
    fn of(message: &HistoryMessage) -> Self {
        let (text, entities) = words(effective_content(&message.content, None));
        Self {
            chat: message.chat_id,
            id: message.id,
            date: message.date,
            deleted: message.extras.deleted_at,
            text,
            entities,
            sender: message.sender,
            outgoing: message.is_outgoing,
            edited: message.extras.edit_date,
            via_bot: message.extras.via_bot_user_id,
            signature: message.author_signature.clone(),
            topic: message.extras.topic,
            forward: message.forward_info.clone(),
            reply: message.reply_to.as_ref().map(Reply::of),
        }
    }

    fn restored(self) -> HistoryMessage {
        let mut content = TextContent::plain(self.text);
        content.entities = covered(&content.text, self.entities);
        HistoryMessage {
            sender: self.sender,
            id: self.id,
            chat_id: self.chat,
            is_outgoing: self.outgoing,
            date: self.date,
            content: MessageContent::Text(content),
            send: SendState::Delivered,
            reply_to: self.reply.map(Reply::restored),
            forward_info: self.forward,
            extras: MessageExtras {
                edit_date: self.edited,
                // A kept row is one that was deleted: 0 would read as live.
                deleted_at: self.deleted.max(1),
                via_bot_user_id: self.via_bot,
                topic: self.topic,
                ..MessageExtras::default()
            },
            interaction_info: None,
            is_pinned: false,
            media_album_id: 0,
            reply_markup: None,
            self_destruct: None,
            auto_delete: None,
            author_signature: self.signature,
            ephemeral: None,
        }
    }
}

/// The entities that cover a part of `text`.
fn covered(text: &str, entities: Vec<TextEntity>) -> Vec<TextEntity> {
    entities
        .into_iter()
        .filter(|entity| text.get(entity.utf8_start..entity.utf8_end).is_some())
        .collect()
}

/// A message in words: its text, or what it was with its caption below.
fn words(content: &MessageContent) -> (String, Vec<TextEntity>) {
    let (what, caption, entities): (String, &str, &[TextEntity]) = match content {
        MessageContent::Text(text) => return (text.text.clone(), text.entities.clone()),
        MessageContent::RichMessage(rich) => return (rich.copy_text(), Vec::new()),
        MessageContent::Photo(c) => (
            tr(keys::IN_DLG_PHOTO).into(),
            &c.caption,
            &c.caption_entities,
        ),
        MessageContent::Video(c) => (
            tr(keys::IN_DLG_VIDEO).into(),
            &c.caption,
            &c.caption_entities,
        ),
        MessageContent::Animation(c) => {
            (tr(keys::Q_OPS_GIF).into(), &c.caption, &c.caption_entities)
        }
        MessageContent::VoiceNote(c) => (
            tr(keys::IN_DLG_AUDIO).into(),
            &c.caption,
            &c.caption_entities,
        ),
        MessageContent::VideoNote(_) => (tr(keys::IN_DLG_VIDEO_MESSAGE).into(), "", &[]),
        MessageContent::Document(c) => (
            if c.file_name.is_empty() {
                tr(keys::IN_DLG_FILE).into()
            } else {
                c.file_name.clone()
            },
            &c.caption,
            &c.caption_entities,
        ),
        MessageContent::Audio(c) => (
            crate::state::song_name(&c.performer, &c.title, &c.file_name),
            &c.caption,
            &c.caption_entities,
        ),
        MessageContent::Sticker(c) => (
            format!("{} {}", tr(keys::IN_DLG_STICKER), c.emoji)
                .trim_end()
                .into(),
            "",
            &[],
        ),
        other => (other.preview(), "", &[]),
    };
    // What it was stands apart from what was written.
    let mut styled = vec![TextEntity {
        utf8_start: 0,
        utf8_end: what.len(),
        kind: TextEntityKind::Italic,
    }];
    if caption.is_empty() {
        return (what, styled);
    }
    let text = format!("{what}\n{caption}");
    let shift = what.len().saturating_add(1);
    styled.extend(entities.iter().map(|entity| TextEntity {
        utf8_start: entity.utf8_start.saturating_add(shift),
        utf8_end: entity.utf8_end.saturating_add(shift),
        kind: entity.kind.clone(),
    }));
    (text, styled)
}

/// What `state` keeps as lines, oldest first; past [`SAVED_MAX`] the oldest
/// are left out.
fn lines(state: &OxiState) -> String {
    let deleted = state
        .kept_newest_first()
        .map(|row| Line::Deleted(Box::new(Row::of(row))));
    let edited = state
        .edits_newest_first()
        .map(|((chat, id), versions)| Line::Edited {
            chat: ChatId(chat),
            id: MessageId(id),
            versions: versions.to_vec(),
        });
    let mut size = 0_usize;
    let mut lines: Vec<String> = deleted
        .chain(edited)
        .filter_map(|line| serde_json::to_string(&line).ok())
        .take_while(|line| {
            size = size.saturating_add(line.len());
            size <= SAVED_MAX
        })
        .collect();
    lines.reverse();
    lines.join("\n")
}

fn parse(plain: &[u8]) -> Saved {
    let mut saved = Saved::default();
    for line in plain.split(|byte| *byte == b'\n') {
        match serde_json::from_slice(line) {
            Ok(Line::Deleted(row)) => saved.kept.push(row.restored()),
            Ok(Line::Edited { chat, id, versions }) => saved.edits.push(((chat.0, id.0), versions)),
            Err(_) => {}
        }
    }
    saved
}

#[cfg(feature = "test-support")]
#[path = "kept_store_probe.rs"]
pub mod probe;

#[cfg(test)]
#[path = "kept_store_tests.rs"]
mod tests;
