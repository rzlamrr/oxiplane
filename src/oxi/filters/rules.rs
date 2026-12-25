//! The user's filter rules and their file.

use crate::ids::ChatId;
use crate::settings::{AccountPaths, save_json_prefs};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Channel and supergroup chat ids are this much below their bare id.
const CHANNEL_BASE: i64 = 1_000_000_000_000;

/// A filter's identity, a random UUID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FilterId([u8; 16]);

impl FilterId {
    /// A random (version 4) id.
    pub fn random() -> Self {
        Self::from_random(rand::random())
    }

    fn from_random(bits: u128) -> Self {
        let versioned = (bits & !(0xF << 76)) | (0x4 << 76);
        Self(((versioned & !(0x3 << 62)) | (0x2 << 62)).to_be_bytes())
    }

    /// Reads a UUID with or without its dashes.
    pub fn parse(text: &str) -> Option<Self> {
        let hex: String = text.chars().filter(|c| *c != '-').collect();
        if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        u128::from_str_radix(&hex, 16)
            .ok()
            .map(|bits| Self(bits.to_be_bytes()))
    }
}

impl std::fmt::Display for FilterId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (ix, byte) in self.0.iter().enumerate() {
            if matches!(ix, 4 | 6 | 8 | 10) {
                f.write_str("-")?;
            }
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl Serialize for FilterId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for FilterId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| serde::de::Error::custom("not a filter id"))
    }
}

/// One regular expression. The JSON names are AyuGram's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegexFilter {
    pub id: FilterId,
    pub text: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub case_insensitive: bool,
    /// Hides the messages that do *not* match.
    #[serde(default)]
    pub reversed: bool,
    /// The one chat it applies to ([`dialog_id`]); `None`: a shared filter,
    /// for every chat but those that exclude it.
    #[serde(default)]
    pub dialog_id: Option<i64>,
}

impl RegexFilter {
    /// A new filter with the choices AyuGram's box starts from.
    pub fn new(text: impl Into<String>, dialog_id: Option<i64>) -> Self {
        Self {
            id: FilterId::random(),
            text: text.into(),
            enabled: true,
            case_insensitive: true,
            reversed: false,
            dialog_id,
        }
    }
}

/// A chat a shared filter does not apply to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Exclusion {
    pub dialog_id: i64,
    pub filter_id: FilterId,
}

/// Everything the user set up, the same for every account. All off and
/// empty until they do.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// The master switch: off, nothing is hidden.
    pub enabled: bool,
    /// Regex filters apply in every chat, not only in channels.
    pub enabled_in_chats: bool,
    /// Messages from blocked users are hidden.
    pub hide_from_blocked: bool,
    pub filters: Vec<RegexFilter>,
    pub exclusions: Vec<Exclusion>,
    /// Users and channels hidden without blocking them ([`dialog_id`]).
    pub shadow_banned: Vec<i64>,
}

impl Rules {
    /// Adds `filter`, or replaces the one with its id.
    pub fn put(&mut self, filter: RegexFilter) {
        match self.filters.iter_mut().find(|known| known.id == filter.id) {
            Some(known) => *known = filter,
            None => self.filters.push(filter),
        }
    }

    /// Removes a filter and the exclusions that name it.
    pub fn remove(&mut self, id: FilterId) {
        self.filters.retain(|filter| filter.id != id);
        self.exclusions.retain(|excluded| excluded.filter_id != id);
    }

    pub fn is_excluded(&self, dialog_id: i64, filter_id: FilterId) -> bool {
        self.exclusions.contains(&Exclusion {
            dialog_id,
            filter_id,
        })
    }

    pub fn set_excluded(&mut self, dialog_id: i64, filter_id: FilterId, excluded: bool) {
        let entry = Exclusion {
            dialog_id,
            filter_id,
        };
        self.exclusions.retain(|known| *known != entry);
        if excluded {
            self.exclusions.push(entry);
        }
    }

    pub fn set_shadow_banned(&mut self, dialog_id: i64, banned: bool) {
        self.shadow_banned.retain(|known| *known != dialog_id);
        if banned {
            self.shadow_banned.push(dialog_id);
        }
    }

    /// Drops every filter and exclusion. The switches and the shadow bans
    /// stay, as in AyuGram.
    pub fn clear_filters(&mut self) {
        self.filters.clear();
        self.exclusions.clear();
    }

    /// The chats with filters or exclusions of their own, with how many of
    /// each, in id order.
    pub fn chats(&self) -> Vec<(i64, usize, usize)> {
        let mut counts = std::collections::BTreeMap::<i64, (usize, usize)>::new();
        for dialog in self.filters.iter().filter_map(|filter| filter.dialog_id) {
            counts.entry(dialog).or_default().0 += 1;
        }
        for excluded in &self.exclusions {
            counts.entry(excluded.dialog_id).or_default().1 += 1;
        }
        counts
            .into_iter()
            .map(|(dialog, (filters, excluded))| (dialog, filters, excluded))
            .collect()
    }
}

/// AyuGram's id for a chat, which rules and backups use: a user's id, or
/// minus the bare id of a group or channel (TDLib writes channels as
/// -100…).
pub fn dialog_id(chat_id: ChatId) -> i64 {
    if chat_id.0 < -CHANNEL_BASE {
        chat_id.0 + CHANNEL_BASE
    } else {
        chat_id.0
    }
}

/// The TDLib chats `dialog_id` may mean, likeliest first: the format does
/// not tell a channel from a basic group.
pub fn chat_ids_of(dialog_id: i64) -> Vec<ChatId> {
    if dialog_id >= 0 {
        vec![ChatId(dialog_id)]
    } else {
        vec![
            ChatId(dialog_id.saturating_sub(CHANNEL_BASE)),
            ChatId(dialog_id),
        ]
    }
}

const FILE: &str = "oxi_filters.json";

/// The saved rules. A missing file is an empty list. A damaged one is too,
/// and is kept under another name, so that the next save does not destroy
/// a list the user wrote.
pub fn load(paths: &AccountPaths) -> Rules {
    let path = paths.root.join(FILE);
    let Ok(bytes) = crate::settings::read_with_pending(&path) else {
        return Rules::default();
    };
    match serde_json::from_slice(&bytes) {
        Ok(rules) => rules,
        Err(err) => {
            log::warn!("message filters could not be read: {err}");
            let _ = std::fs::copy(&path, path.with_extension("json.damaged"));
            Rules::default()
        }
    }
}

pub fn save(paths: &AccountPaths, rules: &Rules) {
    save_json_prefs(paths, FILE, rules);
}
