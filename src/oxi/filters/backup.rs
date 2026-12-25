//! Import and export in the JSON format AyuGram uses on every platform
//! (version 2). Shadow bans and the switches are not part of it.

use super::rules::{Exclusion, FilterId, RegexFilter, Rules};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const VERSION: i64 = 2;

/// Why a text is not a list of filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportError {
    /// Not JSON, or not this format.
    NotFilters,
    /// Written by a later version of the format.
    TooNew,
    /// Everything in it is here already.
    NothingNew,
}

/// What an import would change, worked out before asking the user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Import {
    pub added: Vec<RegexFilter>,
    /// Filters known by id whose text or options differ.
    pub changed: Vec<RegexFilter>,
    pub removed: Vec<FilterId>,
    pub excluded: Vec<Exclusion>,
    pub included: Vec<Exclusion>,
}

impl Import {
    fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    pub fn apply(self, rules: &mut Rules) {
        for id in self.removed {
            rules.remove(id);
        }
        for filter in self.added.into_iter().chain(self.changed) {
            rules.put(filter);
        }
        for entry in self.included {
            rules.set_excluded(entry.dialog_id, entry.filter_id, false);
        }
        for entry in self.excluded {
            rules.set_excluded(entry.dialog_id, entry.filter_id, true);
        }
    }
}

/// The filters and exclusions of `rules` as text to copy. `usernames`
/// names the chats that have one, for clients that do not know them yet.
pub fn export(rules: &Rules, usernames: &BTreeMap<i64, String>) -> String {
    let peers: BTreeMap<String, &String> = usernames
        .iter()
        .map(|(dialog, name)| (dialog.to_string(), name))
        .collect();
    let backup = json!({
        "version": VERSION,
        "filters": rules.filters,
        "exclusions": rules.exclusions,
        "removeFiltersById": null,
        "removeExclusions": null,
        "peers": peers,
    });
    format!("{backup:#}")
}

fn entries<'a, T: serde::de::DeserializeOwned + 'a>(
    root: &'a Value,
    key: &str,
) -> impl Iterator<Item = T> + 'a {
    root.get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        // An entry that cannot be read is left out, not the whole list.
        .filter_map(|entry| T::deserialize(entry).ok())
}

/// Reads `text` and says what it would change in `rules`.
pub fn plan_import(rules: &Rules, text: &str) -> Result<Import, ImportError> {
    let root: Value = serde_json::from_str(text.trim()).map_err(|_| ImportError::NotFilters)?;
    let version = root
        .get("version")
        .and_then(Value::as_i64)
        .ok_or(ImportError::NotFilters)?;
    if version > VERSION {
        return Err(ImportError::TooNew);
    }
    let mut import = Import::default();
    // The last entry of an id wins, as if each were applied in turn.
    let mut incoming: Vec<RegexFilter> = Vec::new();
    for filter in entries::<RegexFilter>(&root, "filters").filter(|f| !f.text.is_empty()) {
        incoming.retain(|earlier| earlier.id != filter.id);
        incoming.push(filter);
    }
    for filter in incoming {
        match rules.filters.iter().find(|known| known.id == filter.id) {
            None => import.added.push(filter),
            Some(known) if *known != filter => import.changed.push(filter),
            Some(_) => {}
        }
    }
    let known = |id: FilterId| rules.filters.iter().any(|filter| filter.id == id);
    import.removed = entries(&root, "removeFiltersById")
        .filter(|id| known(*id))
        .collect();
    import.excluded = entries::<Exclusion>(&root, "exclusions")
        .filter(|entry| !rules.exclusions.contains(entry))
        .collect();
    import.included = entries::<Exclusion>(&root, "removeExclusions")
        .filter(|entry| rules.exclusions.contains(entry))
        .collect();
    if import.is_empty() {
        return Err(ImportError::NothingNew);
    }
    Ok(import)
}
