//! Microsoft Translator through the endpoint of its Android app, which
//! signs every request (AyuGram ported the signature from exteraGram).

use super::http::HttpPost;
use super::{ExternalError, percent_encode};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};

const HOST_PATH: &str = "api.cognitive.microsofttranslator.com/translate?api-version=3.0";
const APP: &str = "MSTranslatorAndroidApp";
/// The app's key, the same in every copy of it.
const SIGNING_KEY: &str =
    "oik6PdDdMnOXemTbwvMn9de/h9lFnfBaCWbGMMZqqoSaQaqUOqjVGm5NqsmjcBI1x+sS9ugjB55HEJWRiFXYFw";

/// Microsoft's code for a language of Oxiplane's table, or `None` for one it
/// does not translate
/// (<https://learn.microsoft.com/azure/ai-services/translator/language-support>).
fn language(code: &str) -> Option<&str> {
    Some(match code {
        "zh-CN" => "zh-Hans",
        "zh-TW" => "zh-Hant",
        "no" => "nb",
        "tl" => "fil",
        "sr" => "sr-Cyrl",
        "mn" => "mn-Cyrl",
        "ku" => "kmr",
        "hmn" => "mww",
        "ny" => "nya",
        "be" | "ceb" | "co" | "eo" | "fy" | "gd" | "haw" | "jv" | "la" | "lb" | "su" | "tg"
        | "yi" => return None,
        same => same,
    })
}

pub(super) fn request(
    texts: &[String],
    to: &str,
    unix: i64,
    nonce: &str,
) -> Result<HttpPost, ExternalError> {
    let to = language(to).ok_or(ExternalError::UnsupportedLanguage)?;
    let path = format!("{HOST_PATH}&from=&to={to}&textType=plain");
    let signature = signature(&path, unix, nonce).ok_or(ExternalError::BadAnswer)?;
    let items: Vec<Value> = texts.iter().map(|text| json!({ "Text": text })).collect();
    Ok(HttpPost {
        url: format!("https://{path}"),
        headers: vec![
            ("User-Agent", "okhttp/4.5.0".to_string()),
            ("Content-Type", "application/json; charset=UTF-8".into()),
            ("X-Mt-Signature", signature),
        ],
        body: Value::Array(items).to_string(),
    })
}

/// `[{"translations": [{"text": translation, "to": "ru"}]}, …]`.
pub(super) fn parse(answer: &Value) -> Option<Vec<String>> {
    answer
        .as_array()?
        .iter()
        .map(|item| {
            let text = item.get("translations")?.get(0)?.get("text")?.as_str()?;
            Some(text.to_string())
        })
        .collect()
}

/// `app::base64(hmac)::date::nonce`, the HMAC over the lower-cased app
/// name, encoded address, date and nonce.
pub(super) fn signature(path: &str, unix: i64, nonce: &str) -> Option<String> {
    let date = http_date(unix);
    let signed = format!("{APP}{}{date}{nonce}", percent_encode(path)).to_lowercase();
    let key = STANDARD_NO_PAD.decode(SIGNING_KEY).ok()?;
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(&key).ok()?;
    mac.update(signed.as_bytes());
    let hash = STANDARD.encode(mac.finalize().into_bytes());
    Some(format!("{APP}::{hash}::{date}::{nonce}"))
}

/// "fri, 25 dec 2026 06:40:38GMT", as the app writes it.
fn http_date(unix: i64) -> String {
    const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let at = crate::local_time::civil_at(unix, 0);
    let day = DAYS.get(usize::from(at.weekday)).copied().unwrap_or("mon");
    let month = MONTHS
        .get(usize::from(at.month).saturating_sub(1))
        .copied()
        .unwrap_or("jan");
    format!(
        "{day}, {:02} {month} {} {:02}:{:02}:{:02}GMT",
        at.day,
        at.year,
        at.hour,
        at.minute,
        unix.rem_euclid(60),
    )
}
