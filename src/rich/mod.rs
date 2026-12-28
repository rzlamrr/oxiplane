//! M2 anniversary rich messages: the page-block model shared by the rich
//! text editor (outgoing `inputPageBlock*`) and the renderer (incoming
//! `pageBlock*`). Schema: TDLib 1.8.67 `schema/td_api.tl` — `richMessage`
//! (:123), `inputRichMessage` (:149), `inputMessageRichMessage` (:6084),
//! `messageRichMessage` (:5143), `pageBlock*` (:4198–:4364),
//! `inputPageBlock*` (:5978–:6071), `richText*` (:4036–:4129).
#![deny(clippy::indexing_slicing)]

use crate::composer::ComposerEntity;
use crate::telegram::envelope::{InlineKeyboardButton, parse_inline_keyboard_button};
use crate::telegram::envelope::{ParsedFile, PhotoContent, VideoContent};
use crate::text::{TextEntity, TextEntityKind};
use serde_json::{Value, json};
use std::path::PathBuf;

mod draft;
mod input;
mod markup;
mod parse;
mod preview;
mod quote;
pub use draft::{RichDraft, text_has_markdown_structure};
pub use input::*;
pub use markup::*;
pub use parse::*;
pub use preview::{MarkupBlocks, PreviewBlocks};
pub use quote::{
    QuoteRichText, QuoteStyle, join_quote_texts, quote_rich_texts_display, rich_message_quote_texts,
};

/// One page block, either parsed from an incoming `pageBlock*` or produced
/// by the rich-text editor. Text is plain; `entities` carry the inline
/// styling so the renderer reuses the normal entity painter.
/// Rich-text composer max length: 32,768 UTF-8 characters (Unicode scalar
/// values) counted over the text of every block, per Telegram's "Rich
/// Message Limits". Entity offsets stay in UTF-16 (`RichWalk::utf16_len`,
/// `src/composer.rs` `out16`); the length limit is a separate unit. Button
/// labels are chrome, not message text, and are not counted.
pub const RICH_TEXT_MAX_CHARS: usize = 32_768;

/// Received media and the TDLib files accompanying it. Editor attachments
/// still use their local source path instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichMedia<T> {
    pub content: T,
    pub files: Vec<ParsedFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RichBlock {
    Paragraph {
        text: String,
        entities: Vec<TextEntity>,
        buttons: Vec<InlineKeyboardButton>,
    },
    Heading {
        level: u8,
        text: String,
        entities: Vec<TextEntity>,
    },
    List {
        ordered: bool,
        items: Vec<RichListItem>,
    },
    Collapsible {
        header: String,
        /// Inline styling, as in [`RichBlock::Paragraph`].
        header_entities: Vec<TextEntity>,
        body: String,
        body_entities: Vec<TextEntity>,
        /// Structured bodies cannot be represented by the editor's text alone.
        body_blocks: Vec<RichBlock>,
        open: bool,
    },
    Document {
        file_name: String,
        caption: String,
        /// Set only for editor-created blocks (outgoing `inputDocumentFile`).
        local_path: Option<PathBuf>,
    },
    Photo {
        caption: String,
        media: Option<Box<RichMedia<PhotoContent>>>,
        /// Set only for editor-created blocks (outgoing `inputPhoto`).
        local_path: Option<PathBuf>,
    },
    Video {
        caption: String,
        media: Option<Box<RichMedia<VideoContent>>>,
        /// Set only for editor-created blocks (outgoing `inputVideo`).
        local_path: Option<PathBuf>,
    },
    /// A received collage: the children stay grouped in their server order.
    Collage {
        blocks: Vec<RichBlock>,
        caption: String,
    },
    Table {
        rows: Vec<Vec<String>>,
    },
    ButtonRow {
        buttons: Vec<InlineKeyboardButton>,
    },
    Divider,
    /// Invisible blocks (`pageBlockAnchor`) — parsed, renders nothing.
    Empty,
    Unsupported {
        type_name: String,
    },
}

impl RichBlock {
    /// Stable preorder numbering, even when a preceding section is folded.
    pub fn block_span(&self) -> usize {
        match self {
            Self::Collapsible { body_blocks, .. }
            | Self::Collage {
                blocks: body_blocks,
                ..
            } => 1 + body_blocks.iter().map(Self::block_span).sum::<usize>(),
            _ => 1,
        }
    }

    pub fn collect_files(&self, files: &mut Vec<ParsedFile>) {
        match self {
            Self::Collapsible { body_blocks, .. }
            | Self::Collage {
                blocks: body_blocks,
                ..
            } => {
                for block in body_blocks {
                    block.collect_files(files);
                }
            }
            Self::Photo {
                media: Some(media), ..
            } => files.extend(media.files.iter().cloned()),
            Self::Video {
                media: Some(media), ..
            } => files.extend(media.files.iter().cloned()),
            _ => {}
        }
    }

    pub fn collect_thumbs(&self, ids: &mut Vec<crate::ids::FileId>) {
        match self {
            Self::Collapsible { body_blocks, .. }
            | Self::Collage {
                blocks: body_blocks,
                ..
            } => {
                for block in body_blocks {
                    block.collect_thumbs(ids);
                }
            }
            Self::Photo {
                media: Some(media), ..
            } if !media.content.has_spoiler => {
                ids.extend(media.content.thumb_size().map(|size| size.file_id));
            }
            Self::Video {
                media: Some(media), ..
            } if !media.content.has_spoiler => {
                ids.extend(media.content.still_thumb());
            }
            _ => {}
        }
    }
    /// Character (Unicode scalar value) count of every text payload in this block.
    pub fn text_char_len(&self) -> usize {
        fn len(s: &str) -> usize {
            s.chars().count()
        }
        match self {
            RichBlock::Paragraph { text, .. } | RichBlock::Heading { text, .. } => len(text),
            RichBlock::List { items, .. } => items.iter().map(|item| len(&item.text)).sum(),
            RichBlock::Collapsible {
                header,
                body,
                body_blocks,
                ..
            } => {
                len(header)
                    + if body_blocks.is_empty() {
                        len(body)
                    } else {
                        body_blocks.iter().map(Self::text_char_len).sum()
                    }
            }
            RichBlock::Document {
                file_name, caption, ..
            } => len(file_name) + len(caption),
            RichBlock::Photo { caption, .. } | RichBlock::Video { caption, .. } => len(caption),
            RichBlock::Collage { blocks, caption } => {
                len(caption) + blocks.iter().map(Self::text_char_len).sum::<usize>()
            }
            RichBlock::Table { rows } => rows.iter().flatten().map(|cell| len(cell)).sum(),
            RichBlock::ButtonRow { .. }
            | RichBlock::Divider
            | RichBlock::Empty
            | RichBlock::Unsupported { .. } => 0,
        }
    }

    /// First text-ish content, for chat-list previews.
    pub fn preview_text(&self) -> Option<&str> {
        match self {
            RichBlock::Paragraph { text, .. } | RichBlock::Heading { text, .. } => {
                (!text.is_empty()).then_some(text.as_str())
            }
            RichBlock::Collapsible { header, .. } => {
                (!header.is_empty()).then_some(header.as_str())
            }
            RichBlock::Document { file_name, .. } => {
                (!file_name.is_empty()).then_some(file_name.as_str())
            }
            RichBlock::Photo { caption, .. } | RichBlock::Video { caption, .. } => {
                (!caption.is_empty()).then_some(caption.as_str())
            }
            RichBlock::Collage { blocks, caption } => (!caption.is_empty())
                .then_some(caption.as_str())
                .or_else(|| blocks.iter().find_map(Self::preview_text)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichListItem {
    /// TDLib's marker for a received item, such as `•` or `3.`. Empty in an
    /// editor item, whose marker comes from its place in the list.
    pub label: String,
    pub text: String,
    /// Inline styling of `text`. Empty in an editor item, whose `text` is
    /// composer markup, as in [`RichBlock::Paragraph`].
    pub entities: Vec<TextEntity>,
    /// `Some` when the item is a checkbox (`has_checkbox`).
    pub checked: Option<bool>,
}
