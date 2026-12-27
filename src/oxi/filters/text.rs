//! The text of a message as filters see it (the same
//! text AyuGram's filters see): the text or caption, each link on a line
//! of its own, the buttons as `<button>label data</button>`, and last
//! `<type>N</type>` with Android's message type number, so an expression
//! can match on any of them.

use crate::telegram::envelope::{
    InlineKeyboardButtonType, KeyboardButtonType, MessageContent, ReplyMarkup, ServiceAction,
    StickerFormat,
};
use crate::text::{TextEntity, TextEntityKind};

/// One message's filter text, kept whole: matching reads it as it is, and
/// a chat list with thousands of previews is judged without copying one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterText {
    /// The body, the buttons and the type line.
    text: String,
    body_end: usize,
    buttons_end: usize,
    kind: u8,
}

impl FilterText {
    /// `service` is the wording of a service message, which filters see as
    /// its text.
    pub fn new(
        content: &MessageContent,
        markup: Option<&ReplyMarkup>,
        service: Option<String>,
    ) -> Self {
        let mut buttons = String::new();
        if let Some(markup) = markup {
            push_buttons(&mut buttons, markup);
        }
        let body = service.map_or_else(|| body(content), |text| text.trim().to_string());
        Self::whole(&body, &buttons, message_type(content))
    }

    fn whole(body: &str, buttons: &str, kind: u8) -> Self {
        let line = type_line(kind);
        Self {
            text: [body, buttons, &line].concat(),
            body_end: body.len(),
            buttons_end: body.len() + buttons.len(),
            kind,
        }
    }

    fn body(&self) -> &str {
        self.text.get(..self.body_end).unwrap_or_default()
    }

    fn buttons(&self) -> &str {
        self.text
            .get(self.body_end..self.buttons_end)
            .unwrap_or_default()
    }

    /// The whole text of a message that is in no album.
    pub fn single(&self) -> &str {
        &self.text
    }

    /// The text of an album, which hides as one: every caption, then each
    /// item's buttons and type.
    pub fn album(items: &[FilterText]) -> String {
        let mut text = String::new();
        for item in items.iter().filter(|item| !item.body().is_empty()) {
            text.push_str(item.body());
            text.push('\n');
        }
        for item in items {
            text.push_str(item.buttons());
        }
        let mut kinds: Vec<u8> = items.iter().map(|item| item.kind).collect();
        kinds.dedup();
        for kind in kinds {
            text.push_str(&type_line(kind));
        }
        text
    }

    /// The content was edited; the buttons stay.
    pub(crate) fn edited(&mut self, content: &MessageContent) {
        *self = Self::whole(&body(content), self.buttons(), message_type(content));
    }
}

fn type_line(kind: u8) -> String {
    format!("\n<type>{kind}</type>")
}

fn with_links(text: &str, entities: &[TextEntity]) -> String {
    let mut out = text.to_string();
    for entity in entities {
        let link = match &entity.kind {
            TextEntityKind::Url => text.get(entity.utf8_start..entity.utf8_end),
            TextEntityKind::TextUrl { url } => Some(url.as_str()),
            _ => None,
        };
        if let Some(link) = link {
            out.push('\n');
            out.push_str(link);
        }
    }
    out.trim().to_string()
}

fn body(content: &MessageContent) -> String {
    match content {
        MessageContent::Text(text) => with_links(&text.text, &text.entities),
        MessageContent::Photo(photo) => with_links(&photo.caption, &photo.caption_entities),
        MessageContent::Document(doc) => with_links(&doc.caption, &doc.caption_entities),
        MessageContent::Animation(gif) => with_links(&gif.caption, &gif.caption_entities),
        MessageContent::Video(video) => with_links(&video.caption, &video.caption_entities),
        MessageContent::VoiceNote(note) => with_links(&note.caption, &note.caption_entities),
        MessageContent::Audio(audio) => with_links(&audio.caption, &audio.caption_entities),
        MessageContent::Widget(widget) => with_links(&widget.caption, &widget.caption_entities),
        MessageContent::Game(game) => with_links(&game.text.text, &game.text.entities),
        MessageContent::RichMessage(rich) => rich.copy_text().trim().to_string(),
        _ => String::new(),
    }
}

fn push_button(out: &mut String, label: &str, data: &str) {
    out.push_str("<button>");
    out.push_str(label);
    out.push(' ');
    out.push_str(data);
    out.push_str("</button>\n");
}

fn push_buttons(out: &mut String, markup: &ReplyMarkup) {
    match markup {
        ReplyMarkup::InlineKeyboard(keyboard) => {
            for button in keyboard.rows.iter().flatten() {
                let data = match &button.kind {
                    InlineKeyboardButtonType::Url { url }
                    | InlineKeyboardButtonType::LoginUrl { url, .. }
                    | InlineKeyboardButtonType::WebApp { url } => url.clone(),
                    InlineKeyboardButtonType::Callback { data }
                    | InlineKeyboardButtonType::CallbackWithPassword { data } => {
                        String::from_utf8_lossy(data).into_owned()
                    }
                    InlineKeyboardButtonType::SwitchInline { query, .. } => query.clone(),
                    InlineKeyboardButtonType::User { user_id } => user_id.to_string(),
                    InlineKeyboardButtonType::CopyText { text } => text.clone(),
                    InlineKeyboardButtonType::CallbackGame
                    | InlineKeyboardButtonType::Buy
                    | InlineKeyboardButtonType::Disabled
                    | InlineKeyboardButtonType::Unknown { .. } => String::new(),
                };
                push_button(out, &button.text, &data);
            }
        }
        ReplyMarkup::ShowKeyboard(keyboard) => {
            for button in keyboard.rows.iter().flatten() {
                let data = match &button.kind {
                    KeyboardButtonType::WebApp { url } => url.as_str(),
                    _ => "",
                };
                push_button(out, &button.text, data);
            }
        }
        ReplyMarkup::ForceReply { .. } | ReplyMarkup::RemoveKeyboard => {}
    }
}

/// Telegram for Android's `MessageObject.TYPE_*`, which AyuGram's filters
/// use on every platform.
fn message_type(content: &MessageContent) -> u8 {
    match content {
        MessageContent::Text(text) if crate::emoji_catalog::is_only_emoji(&text.text) => 19,
        MessageContent::Text(_)
        | MessageContent::Game(_)
        | MessageContent::Invoice(_)
        | MessageContent::Widget(_)
        | MessageContent::Unsupported { .. } => 0,
        MessageContent::Photo(_) => 1,
        MessageContent::VoiceNote(_) => 2,
        MessageContent::Video(_) => 3,
        MessageContent::Location(_) | MessageContent::Venue(_) => 4,
        MessageContent::VideoNote(_) => 5,
        MessageContent::Animation(_) => 8,
        MessageContent::Document(_) => 9,
        MessageContent::Contact(_) => 12,
        MessageContent::Sticker(sticker) if sticker.format == StickerFormat::Webp => 13,
        MessageContent::Sticker(_) | MessageContent::Dice(_) => 15,
        MessageContent::Audio(_) => 14,
        MessageContent::Call { .. } | MessageContent::GroupCallInvitation { .. } => 16,
        MessageContent::Poll(_) | MessageContent::Checklist(_) => 17,
        MessageContent::RichMessage(_) => 36,
        MessageContent::ChatAddedToCommunity { .. } | MessageContent::ChatRemovedFromCommunity => {
            37
        }
        MessageContent::Action(action) => action_type(action),
        MessageContent::ChatTtlChanged { .. }
        | MessageContent::ScreenshotTaken
        | MessageContent::ChatJoinFromCommunity { .. }
        | MessageContent::PaymentSuccessful(_)
        | MessageContent::PaymentReceived(_) => 10,
    }
}

fn action_type(action: &ServiceAction) -> u8 {
    match action {
        ServiceAction::ChatPhoto { .. } => 11,
        ServiceAction::GiftedPremium { .. } | ServiceAction::PremiumGiftCode { .. } => 18,
        ServiceAction::SuggestProfilePhoto { .. } => 21,
        ServiceAction::Background { .. } => 22,
        ServiceAction::Story { .. } => 23,
        ServiceAction::Giveaway { .. } => 26,
        ServiceAction::YouJoinedChannel => 27,
        ServiceAction::GiveawayCompleted { .. } | ServiceAction::GiveawayWinners { .. } => 28,
        ServiceAction::PaidMedia { .. } => 29,
        ServiceAction::GiftedStars { .. }
        | ServiceAction::GiftedGrams { .. }
        | ServiceAction::GiveawayPrizeStars { .. }
        | ServiceAction::Gift { .. }
        | ServiceAction::UpgradedGift { .. }
        | ServiceAction::RefundedUpgradedGift { .. } => 30,
        ServiceAction::Theme {
            gift_name: Some(_), ..
        } => 31,
        ServiceAction::SuggestBirthdate { .. } => 32,
        ServiceAction::GiftOffer { .. } => 33,
        ServiceAction::GiftOfferRejected { .. } => 34,
        ServiceAction::ProtectedDisableRequested { .. } => 35,
        ServiceAction::WithCard { action, .. } => action_type(action),
        _ => 10,
    }
}
