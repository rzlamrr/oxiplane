//! TDLib `formattedText` entities.

use super::*;

/// Keep the entity types Oxiplane renders (Phase 4.1): links, the style
/// entities (`textEntityTypeBold` … `textEntityTypePreCode`), block quotes
/// (`textEntityTypeBlockQuote` / `textEntityTypeExpandableBlockQuote`), and
/// custom emoji (`textEntityTypeCustomEmoji`, rendered as sticker images),
/// and the interactive entities: mentions, hashtags, cashtags, bot
/// commands, emails, phone and bank-card numbers, media timestamps and
/// date-times. Unknown entity types are ignored.
pub(crate) fn parse_text_entities(text: &str, formatted: Option<&Value>) -> Vec<TextEntity> {
    let Some(entries) = formatted
        .and_then(|value| value.get("entities"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries {
        let offset = int53_or_zero(entry.get("offset"));
        let length = int53_or_zero(entry.get("length"));
        if length <= 0 || offset > i32::MAX as i64 || length > i32::MAX as i64 {
            continue;
        }
        let offset = offset.sat_i32();
        let length = length.sat_i32();
        let Ok(start) = utf16_to_utf8_offset(text, offset) else {
            continue;
        };
        let end_units = offset.saturating_add(length);
        let Ok(end) = utf16_to_utf8_offset(text, end_units) else {
            continue;
        };
        if start >= end || end > text.len() {
            continue;
        }
        let type_value = entry.get("type");
        let kind = match type_value
            .and_then(|t| t.get("@type"))
            .and_then(Value::as_str)
        {
            Some("textEntityTypeUrl") => TextEntityKind::Url,
            Some("textEntityTypeTextUrl") => TextEntityKind::TextUrl {
                url: type_value
                    .and_then(|t| t.get("url"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            },
            Some("textEntityTypeMention") => TextEntityKind::Mention,
            Some("textEntityTypeMentionName") => {
                match int64(type_value.and_then(|t| t.get("user_id"))) {
                    Some(user_id) if user_id > 0 => TextEntityKind::MentionName { user_id },
                    _ => continue,
                }
            }
            Some("textEntityTypeHashtag") => TextEntityKind::Hashtag,
            Some("textEntityTypeCashtag") => TextEntityKind::Cashtag,
            Some("textEntityTypeBotCommand") => TextEntityKind::BotCommand,
            Some("textEntityTypeEmailAddress") => TextEntityKind::EmailAddress,
            Some("textEntityTypePhoneNumber") => TextEntityKind::PhoneNumber,
            Some("textEntityTypeBankCardNumber") => TextEntityKind::BankCardNumber,
            Some("textEntityTypeTonAddress") => TextEntityKind::TonAddress,
            Some("textEntityTypeMediaTimestamp") => {
                match int64(type_value.and_then(|t| t.get("media_timestamp"))) {
                    Some(seconds) if (0..=i64::from(i32::MAX)).contains(&seconds) => {
                        TextEntityKind::MediaTimestamp {
                            seconds: seconds.sat_i32(),
                        }
                    }
                    _ => continue,
                }
            }
            Some("textEntityTypeDateTime") => {
                match int64(type_value.and_then(|t| t.get("unix_time"))) {
                    Some(unix_time) if (0..=i64::from(i32::MAX)).contains(&unix_time) => {
                        TextEntityKind::DateTime {
                            unix_time: unix_time.sat_i32(),
                            format: crate::text::date_time_format::DateTimeFormat::from_json(
                                type_value.and_then(|t| t.get("formatting_type")),
                            )
                            .unwrap_or_default(),
                        }
                    }
                    _ => continue,
                }
            }
            Some("textEntityTypeBold") => TextEntityKind::Bold,
            Some("textEntityTypeItalic") => TextEntityKind::Italic,
            Some("textEntityTypeUnderline") => TextEntityKind::Underline,
            Some("textEntityTypeStrikethrough") => TextEntityKind::Strikethrough,
            Some("textEntityTypeSpoiler") => TextEntityKind::Spoiler,
            Some("textEntityTypeCode") => TextEntityKind::Code,
            Some("textEntityTypePre") => TextEntityKind::Pre,
            Some("textEntityTypePreCode") => TextEntityKind::PreCode {
                language: type_value
                    .and_then(|t| t.get("language"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            },
            Some("textEntityTypeBlockQuote") => TextEntityKind::BlockQuote,
            Some("textEntityTypeExpandableBlockQuote") => TextEntityKind::ExpandableBlockQuote,
            Some("textEntityTypeCustomEmoji") => {
                match int64(type_value.and_then(|t| t.get("custom_emoji_id"))) {
                    Some(id) if id > 0 => TextEntityKind::CustomEmoji {
                        custom_emoji_id: id,
                    },
                    // Unresolvable without an id — render the plain text.
                    _ => continue,
                }
            }
            _ => continue,
        };
        out.push(TextEntity {
            utf8_start: start,
            utf8_end: end,
            kind,
        });
    }
    out
}
