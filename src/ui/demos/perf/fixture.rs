//! The synthetic account of the performance scenarios: the same chats and
//! messages in every run.
#![deny(clippy::indexing_slicing)]

use crate::ui::demo::{demo_file_json, demo_media_allowlist, demo_stress_photo_dir};
use oxi::diagnostics::{DiagnosticSink, MemorySink};
use oxi::ids::{AccountKey, ChatId, FileId};
use oxi::state::Session;
use oxi::telegram::client::copy_and_parse;
use oxi::telegram::envelope::{ConnectionState, StickerFormat, StickerItem};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

/// Chats in the list, the open one first.
pub(super) const CHATS: usize = 20;
/// The chat with an unsent draft.
pub(super) const DRAFT_CHAT: usize = 4;
pub(super) const DRAFT_TEXT: &str = "An unsent draft";
/// The chat left scrolled up.
pub(super) const SCROLLED_CHAT: usize = 7;

const DATE: i64 = 1_790_000_000;
const WORDS: [&str; 16] = [
    "window", "morning", "the", "quick", "sketch", "of", "a", "longer", "train", "report", "and",
    "coffee", "before", "nine", "tomorrow", "maybe",
];
const EMOJI: [&str; 12] = [
    "😀",
    "🚀",
    "🎉",
    "👍🏽",
    "👩‍💻",
    "🇮🇩",
    "🔥",
    "🥳",
    "🐙",
    "❤️",
    "🧭",
    "✅",
];
/// The custom emoji the emoji chat animates.
const CUSTOM_EMOJI: i64 = 4343;

pub(super) fn chat_id(index: usize) -> ChatId {
    ChatId(20_001 + index as i64)
}

/// The usual linear congruential step, so the texts vary but never change
/// from run to run.
struct Seed(u64);

impl Seed {
    fn next(&mut self, below: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % below.max(1)
    }

    fn words(&mut self, count: usize) -> String {
        let words: Vec<&str> = (0..count)
            .filter_map(|_| WORDS.get(self.next(WORDS.len())).copied())
            .collect();
        words.join(" ")
    }
}

fn text_content(text: &str, entities: Vec<Value>) -> Value {
    json!({"@type": "messageText", "text": formatted(text, entities)})
}

fn formatted(text: &str, entities: Vec<Value>) -> Value {
    json!({"@type": "formattedText", "text": text, "entities": entities})
}

fn file(id: i32, path: &std::path::Path) -> Value {
    serde_json::from_str(&demo_file_json(id, &path.to_string_lossy(), true)).unwrap_or(Value::Null)
}

fn text_message(seed: &mut Seed) -> Value {
    let length = 3 + seed.next(50);
    let words = seed.words(length);
    text_content(
        &words,
        vec![json!({
            "@type": "textEntity", "offset": 0, "length": 3,
            "type": {"@type": "textEntityTypeBold"},
        })],
    )
}

/// A session with [`CHATS`] chats of 60 text messages, whose first chat
/// holds `messages` instead when given.
fn session(sink: Arc<MemorySink>, messages: Option<Vec<(Value, i64)>>) -> Session {
    let sink: Arc<dyn DiagnosticSink> = sink;
    let mut session = Session::new(AccountKey::primary(), sink.clone());
    session.keep_all_histories();
    session.connection = ConnectionState::Ready;
    let numbers = AtomicU64::new(0);
    let apply = |session: &mut Session, update: Value| {
        if let Some(owned) = copy_and_parse(&update.to_string(), &numbers, &sink) {
            session.apply(owned);
        }
    };
    apply(
        &mut session,
        json!({"@type": "updateAuthorizationState",
            "authorization_state": {"@type": "authorizationStateReady"}}),
    );
    let mut seed = Seed(2);
    let mut first = messages;
    let position = |index: usize| {
        json!({"@type": "chatPosition", "list": {"@type": "chatListMain"},
            "order": (1_000 - index).to_string(), "is_pinned": false})
    };
    for index in 0..CHATS {
        let chat = chat_id(index).0;
        apply(
            &mut session,
            json!({"@type": "updateNewChat", "chat": {
                "id": chat, "title": format!("Chat {}", index + 1),
                "type": {"@type": "chatTypePrivate", "user_id": chat},
                "unread_count": 0, "last_read_inbox_message_id": 1_000_000_000,
                "last_read_outbox_message_id": 1_000_000_000,
            }}),
        );
        let messages = first
            .take()
            .unwrap_or_else(|| (0..60).map(|_| (text_message(&mut seed), 0)).collect());
        let mut last = Value::Null;
        for (row, (content, album)) in messages.into_iter().enumerate() {
            last = json!({
                "@type": "message", "id": 1_000 + row, "chat_id": chat,
                "is_outgoing": row / 3 % 2 == 1, "date": DATE + row as i64 * 40,
                "media_album_id": album.to_string(), "content": content,
            });
            apply(
                &mut session,
                json!({"@type": "updateNewMessage", "message": last}),
            );
        }
        apply(
            &mut session,
            json!({"@type": "updateChatLastMessage", "chat_id": chat,
                "last_message": last, "positions": [position(index)]}),
        );
    }
    apply(
        &mut session,
        json!({"@type": "updateChatDraftMessage", "chat_id": chat_id(DRAFT_CHAT).0,
        "positions": [position(DRAFT_CHAT)], "draft_message": {
            "@type": "draftMessage", "reply_to": null, "date": DATE,
            "content": {"@type": "draftMessageContentText",
                "text": formatted(DRAFT_TEXT, vec![]), "link_preview_options": null},
            "effect_id": "0", "suggested_post_info": null,
        }}),
    );
    let sticker = demo_media_allowlist().join("demo-sticker.tgs");
    apply(
        &mut session,
        json!({"@type": "updateFile", "file": file(CUSTOM_EMOJI as i32, &sticker)}),
    );
    session.stickers.emoji.custom_emoji_stickers.update(|list| {
        list.push(StickerItem {
            custom_emoji_id: Some(CUSTOM_EMOJI),
            id: CUSTOM_EMOJI,
            set_id: 0,
            emoji: "😀".to_string(),
            width: 512,
            height: 512,
            format: StickerFormat::Tgs,
            file_id: FileId(CUSTOM_EMOJI as i32),
            thumb_file_id: None,
            thumb_width: 0,
            thumb_height: 0,
            premium: None,
        });
    });
    session.open_chat(chat_id(0));
    session
}

pub(super) fn chats(sink: Arc<MemorySink>) -> Session {
    session(sink, None)
}

pub(super) fn text(sink: Arc<MemorySink>) -> Session {
    let mut seed = Seed(3);
    let messages = (0..600).map(|_| (text_message(&mut seed), 0)).collect();
    session(sink, Some(messages))
}

/// Albums of two to five pictures, 24 different files in turn, a text
/// between them.
pub(super) fn albums(sink: Arc<MemorySink>) -> Session {
    let root = demo_stress_photo_dir().unwrap_or_else(demo_media_allowlist);
    let mut seed = Seed(5);
    let mut messages = Vec::new();
    for album in 0..120_i64 {
        for _ in 0..2 + seed.next(4) {
            let picture = messages.len() % 24;
            let picture_file = file(
                60_000 + picture as i32,
                &root.join(format!("photo-{picture}.png")),
            );
            messages.push((
                json!({"@type": "messagePhoto", "photo": {"@type": "photo", "has_stickers": false,
                    "sizes": [{"@type": "photoSize", "type": "y", "photo": picture_file,
                        "width": 800, "height": 600, "progressive_sizes": []}]},
                    "caption": formatted("", vec![]), "has_spoiler": false, "is_secret": false}),
                77_000 + album,
            ));
        }
        messages.push((text_message(&mut seed), 0));
    }
    session(sink, Some(messages))
}

pub(super) fn emoji(sink: Arc<MemorySink>) -> Session {
    let mut seed = Seed(7);
    let messages = (0..600)
        .map(|row| {
            let mut line = String::from("😀 ");
            for _ in 0..4 + seed.next(12) {
                line.push_str(EMOJI.get(seed.next(EMOJI.len())).copied().unwrap_or("😀"));
                line.push_str(&seed.words(2));
            }
            // Every fourth message starts with an animated custom emoji.
            let entities = if row % 4 == 0 {
                vec![json!({"@type": "textEntity", "offset": 0, "length": 2,
                    "type": {"@type": "textEntityTypeCustomEmoji",
                        "custom_emoji_id": CUSTOM_EMOJI.to_string()}})]
            } else {
                Vec::new()
            };
            (text_content(&line, entities), 0)
        })
        .collect();
    session(sink, Some(messages))
}

/// Animated stickers (vector and video) and looping clips between texts.
pub(super) fn animated(sink: Arc<MemorySink>) -> Session {
    let root = demo_media_allowlist();
    let mut seed = Seed(11);
    let sticker = |id: i32, name: &str, format: &str| {
        json!({"@type": "messageSticker", "is_premium": false, "sticker": {
            "@type": "sticker", "id": id.to_string(), "set_id": "77", "width": 128, "height": 128,
            "emoji": "😀", "format": {"@type": format},
            "full_type": {"@type": "stickerFullTypeRegular", "premium_animation": null},
            "thumbnail": null, "sticker": file(id, &root.join(name))}})
    };
    let clip = |id: i32, name: &str, width: i32, height: i32| {
        json!({"@type": "messageAnimation", "animation": {
            "@type": "animation", "duration": 2, "width": width, "height": height,
            "file_name": "clip.mp4", "mime_type": "video/mp4", "has_stickers": false,
            "minithumbnail": null, "thumbnail": null, "animation": file(id, &root.join(name))},
            "caption": formatted("", vec![]), "show_caption_above_media": false,
            "has_spoiler": false, "is_secret": false})
    };
    let messages = (0..400)
        .map(|row| {
            let content = match row % 8 {
                0 => sticker(4_501, "demo-sticker.tgs", "stickerFormatTgs"),
                2 => sticker(4_502, "demo-sticker.webm", "stickerFormatWebm"),
                4 => clip(4_503, "demo-gif-loop-wide.mp4", 320, 180),
                6 => sticker(4_504, "demo-sticker-60.tgs", "stickerFormatTgs"),
                _ => text_message(&mut seed),
            };
            (content, 0)
        })
        .collect();
    session(sink, Some(messages))
}

/// Pictures in the open chat, and 40 stickers in the panel.
pub(super) fn soak(sink: Arc<MemorySink>) -> Session {
    let mut session = albums(sink.clone());
    let numbers = AtomicU64::new(session.last_seq);
    crate::ui::composer_ui::apply_ready_stickers(&mut session, &sink, &numbers);
    let Some(first) = session
        .stickers
        .stickers
        .selection
        .stickers
        .first()
        .cloned()
    else {
        return session;
    };
    let sink: Arc<dyn DiagnosticSink> = sink;
    let root = demo_media_allowlist();
    let mut stickers = Vec::new();
    for id in 9_000..9_040 {
        let picture = file(id, &root.join("demo-sticker.tgs"));
        let update = json!({"@type": "updateFile", "file": picture});
        if let Some(owned) = copy_and_parse(&update.to_string(), &numbers, &sink) {
            session.apply(owned);
        }
        let mut sticker = first.clone();
        sticker.id = i64::from(id);
        sticker.file_id = FileId(id);
        sticker.format = StickerFormat::Tgs;
        stickers.push(sticker);
    }
    session.media.media_library.insert(77, stickers);
    session
}
