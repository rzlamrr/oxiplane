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
use super::kept::{EditVersion, OxiState, Saved, Snapshot};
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
use std::borrow::Cow;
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
                .open(sealed)
                .map(|plain| parse(&plain))
                .unwrap_or_default()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Saved::default()),
            Err(err) => Err(err),
        }
    }

    /// Queue what `state` keeps for the settings writer; no file is left
    /// when it keeps nothing. The writer thread does the work: near the
    /// limit it takes longer than a frame.
    pub(crate) fn write(&self, state: &OxiState) {
        if state.kept_counts() == (0, 0) {
            return remove(&self.path);
        }
        let (kept, sealer) = (state.snapshot(), self.sealer.clone());
        crate::settings::write_made_deferred(&self.path, move || {
            sealer
                .seal(lines(&kept))
                .ok_or_else(|| std::io::ErrorKind::InvalidData.into())
        });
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

/// Borrowed from what is kept when it is written, owned when it is read.
// One is alive at a time, so its size does not matter; a box would be an
// allocation for each line.
#[allow(clippy::large_enum_variant)]
#[derive(Serialize, Deserialize)]
enum Line<'a> {
    Deleted(Row<'a>),
    Edited {
        chat: ChatId,
        id: MessageId,
        versions: Cow<'a, [EditVersion]>,
    },
}

#[derive(Serialize, Deserialize)]
struct Row<'a> {
    chat: ChatId,
    id: MessageId,
    date: i32,
    deleted: i32,
    text: Cow<'a, str>,
    #[serde(default, skip_serializing_if = "no_entities")]
    entities: Cow<'a, [TextEntity]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sender: Option<MessageSender>,
    #[serde(default)]
    outgoing: bool,
    #[serde(default)]
    edited: i32,
    #[serde(default)]
    via_bot: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    signature: Option<Cow<'a, str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    topic: Option<MessageTopic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    forward: Option<Cow<'a, MessageForwardInfo>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reply: Option<Reply<'a>>,
}

fn no_entities(entities: &[TextEntity]) -> bool {
    entities.is_empty()
}

#[derive(Serialize, Deserialize)]
enum Reply<'a> {
    Message {
        chat: ChatId,
        message: MessageId,
        quote: Option<Cow<'a, str>>,
        quote_entities: Cow<'a, [TextEntity]>,
        preview: Option<Cow<'a, str>>,
        origin: Option<Cow<'a, MessageOrigin>>,
        origin_date: i32,
    },
    Story {
        chat: ChatId,
        story: i32,
    },
}

impl<'a> Reply<'a> {
    fn of(reply: &'a MessageReplyTo) -> Self {
        match reply {
            MessageReplyTo::Message(to) => Self::Message {
                chat: to.chat_id,
                message: to.message_id,
                quote: to.quote_text.as_deref().map(Cow::Borrowed),
                quote_entities: Cow::Borrowed(&to.quote_entities),
                preview: match &to.content_preview {
                    Some(preview) => Some(Cow::Borrowed(preview)),
                    None => to.content.as_ref().map(|content| content.preview().into()),
                },
                origin: to.origin.as_ref().map(Cow::Borrowed),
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
                quote_entities: covered(
                    quote.as_deref().unwrap_or_default(),
                    quote_entities.into_owned(),
                ),
                quote_text: quote.map(Cow::into_owned),
                content_preview: preview.map(Cow::into_owned),
                origin: origin.map(Cow::into_owned),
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

impl<'a> Row<'a> {
    fn of(message: &'a HistoryMessage) -> Self {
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
            signature: message.author_signature.as_deref().map(Cow::Borrowed),
            topic: message.extras.topic,
            forward: message.forward_info.as_ref().map(Cow::Borrowed),
            reply: message.reply_to.as_ref().map(Reply::of),
        }
    }

    fn restored(self) -> HistoryMessage {
        let mut content = TextContent::plain(self.text.into_owned());
        content.entities = covered(&content.text, self.entities.into_owned());
        HistoryMessage {
            sender: self.sender,
            id: self.id,
            chat_id: self.chat,
            is_outgoing: self.outgoing,
            date: self.date,
            content: MessageContent::Text(content),
            send: SendState::Delivered,
            reply_to: self.reply.map(Reply::restored),
            forward_info: self.forward.map(Cow::into_owned),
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
            author_signature: self.signature.map(Cow::into_owned),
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
fn words(content: &MessageContent) -> (Cow<'_, str>, Cow<'_, [TextEntity]>) {
    let (what, caption, entities): (String, &str, &[TextEntity]) = match content {
        MessageContent::Text(text) => {
            return (Cow::Borrowed(&text.text), Cow::Borrowed(&text.entities));
        }
        MessageContent::RichMessage(rich) => return (rich.copy_text().into(), Cow::Borrowed(&[])),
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
        return (what.into(), styled.into());
    }
    let text = format!("{what}\n{caption}");
    let shift = what.len().saturating_add(1);
    styled.extend(entities.iter().map(|entity| TextEntity {
        utf8_start: entity.utf8_start.saturating_add(shift),
        utf8_end: entity.utf8_end.saturating_add(shift),
        kind: entity.kind.clone(),
    }));
    (text.into(), styled.into())
}

/// About how long the lines are, so that their buffer rarely has to move.
fn expected_len(kept: &Snapshot) -> usize {
    /// The names and numbers of a line.
    const AROUND: usize = 256;
    let deleted = kept.kept.iter().map(|row| match &row.content {
        MessageContent::Text(text) => text.text.len(),
        _ => 0,
    });
    let edited = kept
        .edits
        .iter()
        .map(|(_, versions)| versions.iter().map(|version| version.text.len()).sum());
    deleted
        .chain(edited)
        .fold(0_usize, |sum, text| {
            sum.saturating_add(text).saturating_add(AROUND)
        })
        .min(SAVED_MAX.saturating_add(SAVED_MAX / 16))
}

/// What is kept as lines, oldest first; past [`SAVED_MAX`] the oldest are
/// left out.
fn lines(kept: &Snapshot) -> Vec<u8> {
    let deleted = kept.kept.iter().map(|row| Line::Deleted(Row::of(row)));
    let edited = kept
        .edits
        .iter()
        .map(|((chat, id), versions)| Line::Edited {
            chat: ChatId(*chat),
            id: MessageId(*id),
            versions: Cow::Borrowed(versions),
        });
    let mut size = 0_usize;
    // Which lines fit is known newest first, and the file is oldest first.
    // Each line is turned around as it is added, and all of it at the end,
    // so one buffer is enough.
    let mut out = Vec::with_capacity(expected_len(kept));
    for line in deleted.chain(edited) {
        let before = out.len();
        if before > 0 {
            out.push(b'\n');
        }
        let start = out.len();
        if serde_json::to_writer(&mut out, &line).is_err() {
            out.truncate(before);
            continue;
        }
        size = size.saturating_add(out.len().saturating_sub(start));
        if size > SAVED_MAX {
            out.truncate(before);
            break;
        }
        if let Some(line) = out.get_mut(start..) {
            line.reverse();
        }
    }
    out.reverse();
    out
}

fn parse(plain: &[u8]) -> Saved {
    let mut saved = Saved::default();
    for line in plain.split(|byte| *byte == b'\n') {
        match serde_json::from_slice(line) {
            Ok(Line::Deleted(row)) => saved.kept.push(row.restored().into()),
            Ok(Line::Edited { chat, id, versions }) => {
                saved
                    .edits
                    .push(((chat.0, id.0), versions.into_owned().into()));
            }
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
