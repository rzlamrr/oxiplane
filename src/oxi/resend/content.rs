//! What a message is sent as when it is copied instead of forwarded: the
//! `inputMessage*` built from what Oxiplane holds of it.
use crate::composer::FormattedText;
use crate::ids::FileId;
use crate::state::HistoryMessage;
use crate::telegram::envelope::{
    ChecklistContent, MessageContent, PollContent, SentPreviewOptions, TextContent,
    effective_content,
};
use crate::text::TextEntity;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;

/// Where each file of a job was put for its upload.
pub type Uploads = HashMap<FileId, PathBuf>;

/// How the copies of one job are written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Style {
    /// The messages Telegram forwards itself go without their sender too.
    pub hide_sender: bool,
    pub remove_caption: bool,
    /// Secret chats have no quotes.
    pub strip_quotes: bool,
}

/// A file a copy uploads, and the name it goes by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub file: FileId,
    pub name: String,
}

/// The file `message` needs on disk before it can be copied. A sticker goes
/// by its id, and text needs none.
pub fn source(message: &HistoryMessage) -> Option<Source> {
    let (file, name) = match content_of(message) {
        MessageContent::Photo(photo) => (photo.open_file_id()?, ""),
        MessageContent::Video(video) => (video.file_id, video.file_name.as_str()),
        MessageContent::Animation(clip) => (clip.file_id, clip.file_name.as_str()),
        MessageContent::Document(document) => (document.file_id, document.file_name.as_str()),
        MessageContent::Audio(audio) => (audio.file_id, audio.file_name.as_str()),
        MessageContent::VoiceNote(voice) => (voice.file_id, ""),
        MessageContent::VideoNote(note) => (note.file_id, ""),
        _ => return None,
    };
    Some(Source {
        file,
        name: name.to_owned(),
    })
}

/// Whether `message` can be copied. Media with a self-destruct timer never
/// is: its sender meant it to disappear.
pub fn copyable(message: &HistoryMessage) -> bool {
    if message.pending() || message.self_destruct.is_some() {
        return false;
    }
    match content_of(message) {
        MessageContent::Text(text) => !text.text.trim().is_empty(),
        MessageContent::RichMessage(rich) => !rich.copy_text().trim().is_empty(),
        MessageContent::Photo(photo) => !photo.is_secret && photo.open_file_id().is_some(),
        MessageContent::Video(video) => !video.is_secret && video.file_id.0 != 0,
        MessageContent::Animation(clip) => !clip.is_secret && clip.file_id.0 != 0,
        MessageContent::VideoNote(note) => !note.is_secret && note.file_id.0 != 0,
        MessageContent::Document(document) => document.file_id.0 != 0,
        MessageContent::Audio(audio) => audio.file_id.0 != 0,
        MessageContent::VoiceNote(voice) => voice.file_id.0 != 0,
        MessageContent::Sticker(sticker) => sticker.file_id.0 != 0,
        MessageContent::Poll(_)
        | MessageContent::Checklist(_)
        | MessageContent::Location(_)
        | MessageContent::Venue(_)
        | MessageContent::Contact(_)
        | MessageContent::Dice(_) => true,
        _ => false,
    }
}

fn content_of(message: &HistoryMessage) -> &MessageContent {
    effective_content(&message.content, message.ephemeral.as_ref())
}

/// The `inputMessage*` of a copy of `message`, once its file is in
/// `uploads`. `None` for what cannot be copied or whose file is missing.
pub fn input_content(message: &HistoryMessage, uploads: &Uploads, style: Style) -> Option<Value> {
    if !copyable(message) {
        return None;
    }
    let upload = |file: FileId| -> Option<Value> {
        let path = uploads.get(&file)?.to_str()?;
        Some(json!({ "@type": "inputFileLocal", "path": path }))
    };
    let caption = |text: &str, entities: &[TextEntity]| -> Value {
        if style.remove_caption {
            formatted("", &[], style)
        } else {
            formatted(text, entities, style)
        }
    };
    Some(match content_of(message) {
        MessageContent::Text(text) => text_message(text, style),
        MessageContent::RichMessage(rich) => plain_message(&rich.copy_text()),
        MessageContent::Poll(poll) => plain_message(&poll_text(poll)),
        MessageContent::Checklist(checklist) => plain_message(&checklist_text(checklist)),
        MessageContent::Photo(photo) => {
            let size = photo.largest_size()?;
            json!({
                "@type": "inputMessagePhoto",
                "photo": {
                    "@type": "inputPhoto",
                    "photo": upload(photo.open_file_id()?)?,
                    "thumbnail": Value::Null,
                    "video": Value::Null,
                    "added_sticker_file_ids": [],
                    "width": size.width,
                    "height": size.height,
                },
                "caption": caption(&photo.caption, &photo.caption_entities),
                "show_caption_above_media": photo.show_caption_above_media,
                "self_destruct_type": Value::Null,
                "has_spoiler": photo.has_spoiler,
            })
        }
        MessageContent::Video(video) => json!({
            "@type": "inputMessageVideo",
            "video": {
                "@type": "inputVideo",
                "video": upload(video.file_id)?,
                "thumbnail": Value::Null,
                "cover": Value::Null,
                "start_timestamp": video.start_timestamp,
                "added_sticker_file_ids": [],
                "duration": video.duration,
                "width": video.width,
                "height": video.height,
                "supports_streaming": video.supports_streaming,
            },
            "caption": caption(&video.caption, &video.caption_entities),
            "show_caption_above_media": video.show_caption_above_media,
            "self_destruct_type": Value::Null,
            "has_spoiler": video.has_spoiler,
        }),
        MessageContent::Animation(clip) => json!({
            "@type": "inputMessageAnimation",
            "animation": {
                "@type": "inputAnimation",
                "animation": upload(clip.file_id)?,
                "thumbnail": Value::Null,
                "added_sticker_file_ids": [],
                "duration": clip.duration,
                "width": clip.width,
                "height": clip.height,
            },
            "caption": caption(&clip.caption, &clip.caption_entities),
            "show_caption_above_media": clip.show_caption_above_media,
            "has_spoiler": clip.has_spoiler,
        }),
        MessageContent::Document(document) => json!({
            "@type": "inputMessageDocument",
            "document": {
                "@type": "inputDocument",
                "document": upload(document.file_id)?,
                "thumbnail": Value::Null,
                // It was a file; it stays one.
                "disable_content_type_detection": true,
            },
            "caption": caption(&document.caption, &document.caption_entities),
        }),
        MessageContent::Audio(audio) => json!({
            "@type": "inputMessageAudio",
            "audio": {
                "@type": "inputAudio",
                "audio": upload(audio.file_id)?,
                "album_cover_thumbnail": Value::Null,
                "duration": audio.duration,
                "title": audio.title,
                "performer": audio.performer,
            },
            "caption": caption(&audio.caption, &audio.caption_entities),
        }),
        MessageContent::VoiceNote(voice) => json!({
            "@type": "inputMessageVoiceNote",
            "voice_note": {
                "@type": "inputVoiceNote",
                "voice_note": upload(voice.file_id)?,
                "duration": voice.duration,
                "waveform": base64::Engine::encode(
                    &base64::engine::general_purpose::STANDARD,
                    &voice.waveform,
                ),
            },
            "caption": caption(&voice.caption, &voice.caption_entities),
            "self_destruct_type": Value::Null,
        }),
        MessageContent::VideoNote(note) => json!({
            "@type": "inputMessageVideoNote",
            "video_note": {
                "@type": "inputVideoNote",
                "video_note": upload(note.file_id)?,
                "thumbnail": Value::Null,
                "duration": note.duration,
                "length": note.length,
            },
            "self_destruct_type": Value::Null,
        }),
        MessageContent::Sticker(sticker) => json!({
            "@type": "inputMessageSticker",
            "sticker": {
                "@type": "inputSticker",
                "sticker": { "@type": "inputFileId", "id": sticker.file_id.0 },
                "thumbnail": Value::Null,
                "width": sticker.width,
                "height": sticker.height,
            },
            "emoji": sticker.emoji,
        }),
        // A live location is copied as the place it shows now.
        MessageContent::Location(place) => json!({
            "@type": "inputMessageLocation",
            "location": location(&place.location),
            "live_period": 0,
            "heading": 0,
            "proximity_alert_radius": 0,
        }),
        MessageContent::Venue(venue) => json!({
            "@type": "inputMessageVenue",
            "venue": {
                "@type": "venue",
                "location": location(&venue.location),
                "title": venue.title,
                "address": venue.address,
                "provider": venue.provider,
                "id": "",
                "type": "",
            },
        }),
        MessageContent::Contact(contact) => json!({
            "@type": "inputMessageContact",
            "contact": {
                "@type": "contact",
                "phone_number": contact.phone_number,
                "first_name": contact.first_name,
                "last_name": contact.last_name,
                "vcard": contact.vcard,
                "user_id": contact.user_id,
            },
        }),
        // A new roll, as when anyone forwards a dice without its sender.
        MessageContent::Dice(dice) => json!({
            "@type": "inputMessageDice",
            "emoji": dice.emoji,
            "clear_draft": false,
        }),
        _ => return None,
    })
}

fn formatted(text: &str, entities: &[TextEntity], style: Style) -> Value {
    FormattedText::new(text, entities.to_vec()).to_json(style.strip_quotes)
}

fn location(place: &crate::telegram::envelope::GeoLocation) -> Value {
    json!({
        "@type": "location",
        "latitude": place.latitude(),
        "longitude": place.longitude(),
        "horizontal_accuracy": 0.0,
    })
}

fn plain_message(text: &str) -> Value {
    json!({
        "@type": "inputMessageText",
        "text": formatted(text, &[], Style::default()),
        "link_preview_options": Value::Null,
        "clear_draft": false,
    })
}

fn text_message(text: &TextContent, style: Style) -> Value {
    json!({
        "@type": "inputMessageText",
        "text": formatted(&text.text, &text.entities, style),
        "link_preview_options": preview_options(text.link_preview_options.as_deref()),
        "clear_draft": false,
    })
}

/// The preview as the sender asked for it.
fn preview_options(options: Option<&SentPreviewOptions>) -> Value {
    options.map_or(Value::Null, |options| {
        json!({
            "@type": "linkPreviewOptions",
            "is_disabled": options.is_disabled,
            "url": options.url,
            "force_small_media": options.force_small_media,
            "force_large_media": options.force_large_media,
            "show_above_text": options.show_above_text,
        })
    })
}

/// A poll as text: its votes belong to the original, and a new poll would
/// ask the question again.
fn poll_text(poll: &PollContent) -> String {
    let mut text = format!("\u{1F4CA} {}", poll.poll.question);
    for option in &poll.poll.options {
        text.push_str("\n\u{2022} ");
        text.push_str(&option.text);
    }
    text
}

fn checklist_text(checklist: &ChecklistContent) -> String {
    let mut text = checklist.list.title.clone();
    for task in &checklist.list.tasks {
        text.push_str(if task.is_done() {
            "\n\u{2611} "
        } else {
            "\n\u{2610} "
        });
        text.push_str(&task.text);
    }
    text
}
