//! Google Translate through the endpoint of its web page widget. It takes
//! and returns HTML, so text is escaped on the way out and read back as
//! text on the way in.

use super::http::HttpPost;
use serde_json::{Value, json};

const URL: &str = "https://translate-pa.googleapis.com/v1/translateHtml";
/// The widget's public key, the same for everyone.
const API_KEY: &str = "AIzaSyATBXajvzQLTDHEQbcpq0Ihe0vWDHmO520";

pub(super) fn request(texts: &[String], to: &str) -> HttpPost {
    let html: Vec<String> = texts.iter().map(|text| to_html(text)).collect();
    HttpPost {
        url: URL.to_string(),
        headers: vec![
            ("Content-Type", "application/json+protobuf".to_string()),
            ("Accept", "application/json".to_string()),
            ("X-Goog-Api-Key", API_KEY.to_string()),
        ],
        body: json!([[html, "auto", to], "wt_lib"]).to_string(),
    }
}

/// `[[translation, …], [source language, …]]`.
pub(super) fn parse(answer: &Value) -> Option<Vec<String>> {
    answer
        .get(0)?
        .as_array()?
        .iter()
        .map(|text| text.as_str().map(from_html))
        .collect()
}

fn to_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("<br>"),
            c => out.push(c),
        }
    }
    out
}

/// The answer's HTML as text: `<br>` is a line break (the space Google adds
/// after one goes), any other tag is dropped, and entities are decoded.
fn from_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find(['<', '&']) {
        let (before, special) = rest.split_at(at);
        out.push_str(before);
        let end = if special.starts_with('<') { '>' } else { ';' };
        let Some((token, after)) = special.split_once(end) else {
            out.push_str(special);
            return out;
        };
        if end == '>' {
            rest = after;
            let name = token.trim_start_matches('<').trim_end_matches('/').trim();
            if name.eq_ignore_ascii_case("br") {
                out.push('\n');
                rest = after.strip_prefix(' ').unwrap_or(after);
            }
        } else if let Some(c) = entity(token.trim_start_matches('&')) {
            out.push(c);
            rest = after;
        } else {
            // A bare ampersand.
            out.push('&');
            rest = special.strip_prefix('&').unwrap_or_default();
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        _ => {
            let code = name.strip_prefix('#')?;
            let code = match code.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => code.parse().ok()?,
            };
            char::from_u32(code).filter(|c| *c != '\0')?
        }
    })
}
