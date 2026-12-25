//! Translation providers other than Telegram: Google, Yandex and Microsoft.
//!
//! Adapted from AyuGram Desktop's `ayu/features/translator`. Telegram's own
//! translator answers through TDLib; the ones here take plain text over
//! HTTPS. A provider is two pure functions ([`request`] and [`parse`]), the
//! worker that runs them is [`queue::TranslateQueue`], and the driver
//! (`connect/translate_external.rs`) turns its answers into the same
//! `Translation` entries TDLib's answers end in, so the translate box, the
//! bar and the translated chat do not know who translated.
//!
//! These are the providers' own app and web endpoints, not contracted APIs:
//! they may change or refuse without notice, which shows as "Translate
//! failed.".
#![deny(clippy::indexing_slicing)]

mod google;
pub mod http;
mod microsoft;
pub mod queue;
pub mod rich;
mod yandex;

use http::HttpPost;
use serde::{Deserialize, Deserializer, Serialize};

/// Who translates messages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TranslateProvider {
    #[default]
    Telegram,
    Google,
    Yandex,
    Microsoft,
}

impl TranslateProvider {
    pub const ALL: [Self; 4] = [Self::Telegram, Self::Google, Self::Yandex, Self::Microsoft];

    /// The brand name, the same in every language.
    pub fn name(self) -> &'static str {
        match self {
            Self::Telegram => "Telegram",
            Self::Google => "Google",
            Self::Yandex => "Yandex",
            Self::Microsoft => "Microsoft",
        }
    }

    /// Text goes to a server that is not Telegram's.
    pub fn is_external(self) -> bool {
        self != Self::Telegram
    }

    fn parse(raw: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|provider| provider.name().eq_ignore_ascii_case(raw.trim()))
            .unwrap_or_default()
    }
}

/// A provider this build does not know reads as Telegram, so it cannot
/// reset the other translation settings stored in the same file.
impl<'de> Deserialize<'de> for TranslateProvider {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = serde_json::Value::deserialize(deserializer)?;
        Ok(raw.as_str().map(Self::parse).unwrap_or_default())
    }
}

/// Why a translation did not come back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ExternalError {
    #[error("the provider does not translate into this language")]
    UnsupportedLanguage,
    #[error("the provider could not be reached")]
    Unreachable,
    #[error("the provider refused the request ({0})")]
    Refused(u16),
    #[error("the provider's answer could not be read")]
    BadAnswer,
}

impl ExternalError {
    /// Whether the same request may succeed a moment later.
    pub(crate) fn is_transient(self) -> bool {
        match self {
            Self::Unreachable | Self::BadAnswer => true,
            Self::Refused(status) => matches!(status, 408 | 429 | 500..),
            Self::UnsupportedLanguage => false,
        }
    }
}

/// The request that translates `texts` into `to` (a code of
/// [`crate::translate::LANGUAGES`]); the source language is left to the
/// provider. `Telegram` has none.
pub(crate) fn request(
    provider: TranslateProvider,
    texts: &[String],
    to: &str,
) -> Result<HttpPost, ExternalError> {
    match provider {
        TranslateProvider::Telegram => Err(ExternalError::UnsupportedLanguage),
        TranslateProvider::Google => Ok(google::request(texts, to)),
        TranslateProvider::Yandex => yandex::request(texts, to),
        TranslateProvider::Microsoft => {
            microsoft::request(texts, to, crate::clock::unix_now_secs(), &nonce())
        }
    }
}

/// The translations in a provider's answer, one for each of the `count`
/// texts asked for.
pub(crate) fn parse(
    provider: TranslateProvider,
    body: &[u8],
    count: usize,
) -> Result<Vec<String>, ExternalError> {
    let value: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| ExternalError::BadAnswer)?;
    let texts = match provider {
        TranslateProvider::Telegram => None,
        TranslateProvider::Google => google::parse(&value),
        TranslateProvider::Yandex => yandex::parse(&value),
        TranslateProvider::Microsoft => microsoft::parse(&value),
    }
    .ok_or(ExternalError::BadAnswer)?;
    let complete = texts.len() == count && texts.iter().all(|text| !text.trim().is_empty());
    complete.then_some(texts).ok_or(ExternalError::BadAnswer)
}

/// 32 random hex digits (a UUID without its dashes).
fn nonce() -> String {
    use rand::Rng;
    let mut bytes = [0u8; 16];
    rand::rng().fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Percent-encoding that keeps only the unreserved characters.
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests;
