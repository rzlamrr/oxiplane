//! The chat list's search finds a chat by its id, in either form a profile
//! shows (`oxi::options::peer_id_text`).
//!
//! AyuGram hands an id it does not know to a bot of someone else. Oxiplane
//! asks only TDLib, so nobody learns whom the user looks for, and an account
//! Telegram never showed here is not found.

use crate::ids::ChatId;
use crate::search_tabs::SearchTab;
use crate::state::Session;
use crate::state::fetch::Fetch;

/// Shorter numbers are years, prices and codes, not ids.
const MIN_DIGITS: usize = 5;

/// TDLib's (and the Bot API's) ids of supergroups and channels are this much
/// below zero.
const SUPERGROUP_BASE: i64 = -1_000_000_000_000;

/// The id a query is, `None` for any other text.
pub fn id_in_query(query: &str) -> Option<i64> {
    let query = query.trim();
    let digits = query.strip_prefix('-').unwrap_or(query);
    let numeric = digits.len() >= MIN_DIGITS && digits.bytes().all(|b| b.is_ascii_digit());
    numeric.then(|| query.parse().ok()).flatten()
}

impl Session {
    /// The query of the open search is an id: the loaded chats it can mean go
    /// above the other hits. That is the chat itself, or for an id without
    /// its sign also the group or channel Telegram's own API numbers so.
    /// Returns the id while no loaded chat has it.
    pub(crate) fn match_loaded_id(&mut self, query: &str) -> Option<i64> {
        let search = &self.search.search;
        if SearchTab::of(&search.filters) != SearchTab::Chats || search.community_filter.is_some() {
            return None;
        }
        let id = id_in_query(query)?;
        let bare = (id > 0).then_some([id.checked_neg(), SUPERGROUP_BASE.checked_sub(id)]);
        let loaded: Vec<ChatId> = [Some(id)]
            .into_iter()
            .chain(bare.into_iter().flatten())
            .flatten()
            .filter(|id| self.chats.contains_key(id))
            .map(ChatId)
            .collect();
        if loaded.is_empty() {
            return Some(id);
        }
        self.search.search.by_id = Fetch::Ready(loaded);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::id_in_query;

    #[test]
    fn only_a_whole_number_is_an_id() {
        assert_eq!(id_in_query(" 123456789 "), Some(123456789));
        assert_eq!(id_in_query("-1001234567890"), Some(-1001234567890));
        for text in [
            "",
            "-",
            "2024",
            "+12025550123",
            "12 345 678",
            "id 123456",
            "--12345",
        ] {
            assert_eq!(id_in_query(text), None, "{text}");
        }
        assert_eq!(id_in_query("99999999999999999999999"), None);
    }
}
