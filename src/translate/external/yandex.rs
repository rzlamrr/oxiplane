//! Yandex Translate through the endpoint of its Android app.

use super::http::HttpPost;
use super::{ExternalError, nonce, percent_encode};
use serde_json::Value;
use std::sync::OnceLock;

const URL: &str = "https://translate.yandex.net/api/v1/tr.json/translate";
/// The endpoint answers the app only.
const USER_AGENT: &str = "ru.yandex.translate/21.15.4.21402814 (Xiaomi Redmi K20 Pro; Android 11)";

/// The languages of Oxiplane's table Yandex translates into.
const LANGUAGES: &[&str] = &[
    "az", "sq", "am", "en", "ar", "hy", "af", "eu", "be", "bn", "my", "bg", "bs", "cy", "hu", "vi",
    "ht", "gl", "nl", "el", "ka", "gu", "da", "he", "yi", "id", "ga", "it", "is", "es", "kk", "kn",
    "ca", "ky", "zh", "ko", "xh", "km", "lo", "la", "lv", "lt", "lb", "mg", "ms", "ml", "mt", "mk",
    "mi", "mr", "mn", "de", "ne", "no", "pa", "fa", "pl", "pt", "ro", "ru", "ceb", "sr", "si",
    "sk", "sl", "sw", "su", "tg", "th", "tl", "ta", "tt", "te", "tr", "uz", "uk", "ur", "fi", "fr",
    "hi", "hr", "cs", "sv", "gd", "et", "eo", "jv", "ja",
];

/// One id for the run of the app, as the Android app keeps one.
fn client_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(nonce)
}

pub(super) fn request(texts: &[String], to: &str) -> Result<HttpPost, ExternalError> {
    // One code for both Chinese scripts.
    let to = if to.starts_with("zh") { "zh" } else { to };
    if !LANGUAGES.contains(&to) {
        return Err(ExternalError::UnsupportedLanguage);
    }
    let mut body = format!("lang={to}");
    for text in texts {
        body.push_str("&text=");
        body.push_str(&percent_encode(text));
    }
    Ok(HttpPost {
        url: format!("{URL}?srv=android&id={}-0-0", client_id()),
        headers: vec![
            ("User-Agent", USER_AGENT.to_string()),
            (
                "Content-Type",
                "application/x-www-form-urlencoded".to_string(),
            ),
        ],
        body,
    })
}

/// `{"code": 200, "lang": "en-ru", "text": [translation, …]}`.
pub(super) fn parse(answer: &Value) -> Option<Vec<String>> {
    answer
        .get("text")?
        .as_array()?
        .iter()
        .map(|text| text.as_str().map(str::to_string))
        .collect()
}
