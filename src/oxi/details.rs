//! What the message menu's Details page lists about a message (AyuGram
//! `AddMessageDetailsAction`): its counters, id and dates, then its file.
//! Pure: the page draws the rows and copies the value of a clicked one.

use crate::lang::{Key, keys};
use crate::state::{HistoryMessage, Session};
use crate::telegram::envelope::{
    MessageContent, StickerFormat, effective_content, format_size_text,
};

/// One line of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailKind {
    Views,
    Shares,
    Id,
    Date,
    EditDate,
    ForwardDate,
    FileSize,
    Mime,
    FileName,
    Resolution,
    Bitrate,
    Datacenter,
    PackOwner,
}

/// The page's three blocks; a separator goes between two that show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailBlock {
    Post,
    Message,
    Media,
}

impl DetailKind {
    pub fn label(self) -> Key {
        match self {
            Self::Views => keys::STATS_OVERVIEW_MESSAGE_VIEWS,
            Self::Shares => keys::Q_OXI_DETAILS_SHARES,
            Self::Id => keys::Q_OXI_DETAILS_ID,
            Self::Date => keys::GIFT_LINK_LABEL_DATE,
            Self::EditDate => keys::Q_OXI_DETAILS_EDIT_DATE,
            Self::ForwardDate => keys::Q_OXI_DETAILS_FORWARD_DATE,
            Self::FileSize => keys::Q_OXI_DETAILS_FILE_SIZE,
            Self::Mime => keys::Q_OXI_DETAILS_MIME,
            Self::FileName => keys::Q_OXI_DETAILS_FILE_NAME,
            Self::Resolution => keys::Q_OXI_DETAILS_RESOLUTION,
            Self::Bitrate => keys::Q_OXI_DETAILS_BITRATE,
            Self::Datacenter => keys::Q_OXI_DETAILS_DATACENTER,
            Self::PackOwner => keys::Q_OXI_DETAILS_PACK_OWNER,
        }
    }

    pub fn block(self) -> DetailBlock {
        match self {
            Self::Views | Self::Shares => DetailBlock::Post,
            Self::Id | Self::Date | Self::EditDate | Self::ForwardDate => DetailBlock::Message,
            _ => DetailBlock::Media,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detail {
    pub kind: DetailKind,
    /// What a click copies.
    pub value: String,
}

impl Detail {
    /// What the row shows: the value, a long file name by its end (where
    /// the extension is).
    pub fn shown(&self) -> String {
        const NAME_TAIL: usize = 20;
        let length = self.value.chars().count();
        if self.kind == DetailKind::FileName && length > NAME_TAIL {
            let tail: String = self.value.chars().skip(length - NAME_TAIL).collect();
            return format!("\u{2026}{tail}");
        }
        self.value.clone()
    }
}

/// The id a message has on the server, which links and other clients use.
/// TDLib shifts it left by 20 bits; an id with low bits set is TDLib's own
/// (a message not sent yet) and stays as it is.
pub fn server_message_id(id: i64) -> i64 {
    const SHIFT: u32 = 20;
    if id > 0 && id.trailing_zeros() >= SHIFT {
        id >> SHIFT
    } else {
        id
    }
}

/// The user who created sticker set `set_id`: Telegram builds the id from
/// the owner's.
pub fn pack_owner(set_id: i64) -> Option<i64> {
    let bits = set_id as u64;
    let mut owner = bits >> 32;
    if (bits >> 16) & 0xff == 0x3f {
        owner |= 0x8000_0000;
    }
    if (bits >> 24) & 0xff != 0 {
        owner += 0x1_0000_0000;
    }
    i64::try_from(owner).ok().filter(|owner| *owner > 0)
}

/// "2026-12-25 13:18:05", local time.
fn full_date(unix: i32) -> String {
    let time = crate::local_time::civil_local(i64::from(unix));
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        time.year,
        time.month,
        time.day,
        time.hour,
        time.minute,
        unix.rem_euclid(60)
    )
}

/// What a message's file says about itself.
#[derive(Default)]
struct MediaFacts<'a> {
    mime: &'a str,
    name: &'a str,
    width: i32,
    height: i32,
    duration: i32,
    set_id: i64,
}

fn media_facts(content: &MessageContent) -> Option<MediaFacts<'_>> {
    Some(match content {
        MessageContent::Photo(photo) => {
            let size = photo.largest_size()?;
            MediaFacts {
                mime: "image/jpeg",
                width: size.width,
                height: size.height,
                ..Default::default()
            }
        }
        MessageContent::Document(document) => MediaFacts {
            mime: &document.mime_type,
            name: &document.file_name,
            ..Default::default()
        },
        MessageContent::Video(video) => MediaFacts {
            mime: &video.mime_type,
            name: &video.file_name,
            width: video.width,
            height: video.height,
            duration: video.duration,
            ..Default::default()
        },
        MessageContent::Animation(clip) => MediaFacts {
            mime: &clip.mime_type,
            name: &clip.file_name,
            width: clip.width,
            height: clip.height,
            duration: clip.duration,
            ..Default::default()
        },
        MessageContent::Audio(audio) => MediaFacts {
            mime: &audio.mime_type,
            name: &audio.file_name,
            duration: audio.duration,
            ..Default::default()
        },
        MessageContent::VoiceNote(voice) => MediaFacts {
            mime: &voice.mime_type,
            duration: voice.duration,
            ..Default::default()
        },
        MessageContent::VideoNote(note) => MediaFacts {
            mime: "video/mp4",
            width: note.length,
            height: note.length,
            duration: note.duration,
            ..Default::default()
        },
        MessageContent::Sticker(sticker) => MediaFacts {
            mime: match sticker.format {
                StickerFormat::Webp => "image/webp",
                StickerFormat::Tgs => "application/x-tgsticker",
                StickerFormat::Webm => "video/webm",
                StickerFormat::Unknown => "",
            },
            width: sticker.width,
            height: sticker.height,
            set_id: sticker.set_id,
            ..Default::default()
        },
        _ => return None,
    })
}

/// The Details page of `message`, in order. Empty for a message that is not
/// on the server.
pub fn message_details(session: &Session, message: &HistoryMessage) -> Vec<Detail> {
    if message.pending() || message.id.0 <= 0 {
        return Vec::new();
    }
    let mut details = Vec::new();
    let mut push = |kind, value: String| {
        if !value.is_empty() {
            details.push(Detail { kind, value });
        }
    };
    if let Some(info) = &message.interaction_info {
        if info.view_count > 0 {
            push(DetailKind::Views, info.view_count.to_string());
        }
        if info.forward_count > 0 {
            push(DetailKind::Shares, info.forward_count.to_string());
        }
    }
    push(DetailKind::Id, server_message_id(message.id.0).to_string());
    if message.date > 0 {
        push(DetailKind::Date, full_date(message.date));
    }
    if message.extras.edit_date > 0 {
        push(DetailKind::EditDate, full_date(message.extras.edit_date));
    }
    if let Some(forward) = message
        .forward_info
        .as_ref()
        .filter(|forward| forward.date > 0 && forward.psa_type.is_empty())
    {
        push(DetailKind::ForwardDate, full_date(forward.date));
    }

    let content = effective_content(&message.content, message.ephemeral.as_ref());
    if let (Some(facts), Some(target)) = (
        media_facts(content),
        crate::message_menu::media_target(content),
    ) {
        let file_id = match content {
            MessageContent::Photo(photo) => photo.open_file_id().unwrap_or(target.file_id),
            _ => target.file_id,
        };
        let file = session.file(file_id);
        let size = file.map_or(0, |file| file.display_size());
        if size > 0 {
            push(DetailKind::FileSize, format_size_text(size));
        }
        push(DetailKind::Mime, facts.mime.to_owned());
        push(DetailKind::FileName, facts.name.to_owned());
        if facts.width > 0 && facts.height > 0 {
            push(
                DetailKind::Resolution,
                format!("{}x{}", facts.width, facts.height),
            );
        }
        if size > 0 && facts.duration > 0 {
            // Bits a millisecond are kilobits a second.
            let kbps = size.saturating_mul(8) / (i64::from(facts.duration) * 1000);
            push(DetailKind::Bitrate, format!("{kbps} kbps"));
        }
        if let Some(datacenter) = file.and_then(|file| file.datacenter) {
            push(
                DetailKind::Datacenter,
                crate::oxi::remote_file_id::datacenter_label(datacenter),
            );
        }
        if let Some(owner) = pack_owner(facts.set_id) {
            push(DetailKind::PackOwner, owner_text(session, owner));
        }
    } else {
        // Custom emoji: the owner, when every pack in the message is theirs.
        let packs = session.message_emoji_pack_ids(content);
        let mut owners = packs.iter().map(|&set_id| pack_owner(set_id));
        if let Some(Some(owner)) = owners.next()
            && owners.all(|other| other == Some(owner))
        {
            push(DetailKind::PackOwner, owner_text(session, owner));
        }
    }
    details
}

/// The owner by name when the user is known, always with the id.
fn owner_text(session: &Session, owner: i64) -> String {
    match session.user(owner) {
        Some(user) => format!("{} ({owner})", user.display_name()),
        None => owner.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_id_is_the_servers() {
        assert_eq!(server_message_id(1234 << 20), 1234);
        // Not sent yet, or a demo's own numbering.
        assert_eq!(server_message_id((1234 << 20) + 1), (1234 << 20) + 1);
        assert_eq!(server_message_id(0), 0);
    }

    #[test]
    fn a_pack_id_names_its_owner() {
        assert_eq!(pack_owner(0), None);
        assert_eq!(pack_owner((777_000 << 32) | 5), Some(777_000));
        // The high bit of a 32-bit id, and ids past 32 bits.
        assert_eq!(pack_owner((5 << 32) | (0x3f << 16)), Some(0x8000_0000 + 5));
        assert_eq!(pack_owner((5 << 32) | (1 << 24)), Some(0x1_0000_0000 + 5));
    }

    #[test]
    fn a_long_file_name_shows_its_end_and_copies_whole() {
        let detail = Detail {
            kind: DetailKind::FileName,
            value: "a very long name of a document.pdf".into(),
        };
        assert_eq!(detail.shown(), "\u{2026}me of a document.pdf");
        assert_eq!(detail.shown().chars().count(), 21);
    }
}
