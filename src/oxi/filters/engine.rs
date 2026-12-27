//! The rules compiled for matching, and the decision for one
//! text.

use super::rules::{FilterId, Rules};
use fancy_regex::{Regex, RegexBuilder};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

/// Steps an expression may take on one message before it counts as no
/// match, so a runaway pattern cannot hang the window.
const BACKTRACK_LIMIT: usize = 200_000;
/// Decisions remembered before the memory starts over.
const MEMO_MAX: usize = 20_000;

struct Pattern {
    regex: Regex,
    reversed: bool,
}

impl Pattern {
    /// An expression that gives up counts as not hiding, reversed or not.
    fn hides(&self, text: &str) -> bool {
        self.regex
            .is_match(text)
            .is_ok_and(|found| found != self.reversed)
    }
}

/// AyuGram compiles with ICU's `UREGEX_MULTILINE`: `^` and `$` match at
/// every line.
fn compile(text: &str, case_insensitive: bool) -> Result<Regex, Box<fancy_regex::Error>> {
    RegexBuilder::new(text)
        .multi_line(true)
        .case_insensitive(case_insensitive)
        .backtrack_limit(BACKTRACK_LIMIT)
        .build()
        .map_err(Box::new)
}

/// What is wrong with an expression, for the edit box.
pub fn check_pattern(text: &str) -> Result<(), String> {
    compile(text, false)
        .map(drop)
        .map_err(|err| err.to_string())
}

/// An expression that matches `text` and nothing else.
pub fn literal_pattern(text: &str) -> String {
    fancy_regex::escape(text).into_owned()
}

/// The rules with their expressions compiled. Immutable: a change of rules
/// makes a new one, shared by every session.
#[derive(Default)]
pub struct Engine {
    rules: Rules,
    shared: Vec<(FilterId, Pattern)>,
    by_dialog: HashMap<i64, Vec<Pattern>>,
    excluded: HashMap<i64, HashSet<FilterId>>,
    banned: HashSet<i64>,
    /// Decisions made, by dialog and text: rows and previews ask about the
    /// same messages again and again.
    memo: Mutex<HashMap<(i64, u64), bool>>,
    #[cfg(any(test, feature = "test-support"))]
    matched: std::sync::atomic::AtomicUsize,
}

impl Engine {
    /// Filters that are off, empty or broken take no part.
    pub fn new(rules: Rules) -> Self {
        let mut shared = Vec::new();
        let mut by_dialog: HashMap<i64, Vec<Pattern>> = HashMap::new();
        for filter in &rules.filters {
            if !filter.enabled || filter.text.is_empty() {
                continue;
            }
            let Ok(regex) = compile(&filter.text, filter.case_insensitive) else {
                continue;
            };
            let pattern = Pattern {
                regex,
                reversed: filter.reversed,
            };
            match filter.dialog_id {
                Some(dialog) => by_dialog.entry(dialog).or_default().push(pattern),
                None => shared.push((filter.id, pattern)),
            }
        }
        let mut excluded: HashMap<i64, HashSet<FilterId>> = HashMap::new();
        for entry in &rules.exclusions {
            excluded
                .entry(entry.dialog_id)
                .or_default()
                .insert(entry.filter_id);
        }
        let banned = rules.shadow_banned.iter().copied().collect();
        Self {
            rules,
            shared,
            by_dialog,
            excluded,
            banned,
            memo: Mutex::default(),
            #[cfg(any(test, feature = "test-support"))]
            matched: std::sync::atomic::AtomicUsize::default(),
        }
    }

    /// How many texts were matched, rather than remembered.
    #[cfg(any(test, feature = "test-support"))]
    pub fn matched(&self) -> usize {
        self.matched.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    pub fn is_shadow_banned(&self, dialog_id: i64) -> bool {
        self.banned.contains(&dialog_id)
    }

    /// Whether any expression could hide a message of `dialog_id`. Outside
    /// channels that takes the "in chats" switch, for the chat's own
    /// filters too (AyuGram's `isEnabled`).
    pub fn has_patterns_for(&self, dialog_id: i64, is_channel: bool) -> bool {
        self.rules.enabled
            && (is_channel || self.rules.enabled_in_chats)
            && (!self.shared.is_empty() || self.by_dialog.contains_key(&dialog_id))
    }

    /// Whether an expression hides `text` in `dialog_id`: the chat's own
    /// filters, then the shared ones it does not exclude.
    pub fn hides_text(&self, dialog_id: i64, text: &str) -> bool {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut hasher);
        let key = (dialog_id, hasher.finish());
        if let Some(known) = crate::locks::lock_or_recover(&self.memo).get(&key) {
            return *known;
        }
        #[cfg(any(test, feature = "test-support"))]
        self.matched
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let excluded = self.excluded.get(&dialog_id);
        let hidden = self
            .by_dialog
            .get(&dialog_id)
            .is_some_and(|own| own.iter().any(|pattern| pattern.hides(text)))
            || self.shared.iter().any(|(id, pattern)| {
                !excluded.is_some_and(|ids| ids.contains(id)) && pattern.hides(text)
            });
        let mut memo = crate::locks::lock_or_recover(&self.memo);
        if memo.len() >= MEMO_MAX {
            memo.clear();
        }
        memo.insert(key, hidden);
        hidden
    }
}

/// The rules every session starts with: none until the app installs the
/// saved ones, so a session built without the app hides nothing.
static CURRENT: Mutex<Option<Arc<Engine>>> = Mutex::new(None);

thread_local! {
    /// This thread's own copy, once it is isolated.
    static LOCAL: std::cell::RefCell<Option<Arc<Engine>>> = const { std::cell::RefCell::new(None) };
}

/// Keep the rules for the calling thread alone from now on, with none set:
/// tests run in parallel on threads of their own.
#[doc(hidden)]
pub fn isolate_for_tests() {
    let _ = LOCAL.try_with(|local| local.replace(Some(Arc::default())));
}

/// The rules in force, compiled.
pub fn current() -> Arc<Engine> {
    let local = LOCAL.try_with(|local| {
        local.take().inspect(|own| {
            local.replace(Some(own.clone()));
        })
    });
    local
        .ok()
        .flatten()
        .or_else(|| crate::locks::lock_or_recover(&CURRENT).clone())
        .unwrap_or_default()
}

/// Compile `rules` and put them in force for sessions made from now on.
/// Those there are take the answer through `Session::set_message_filters`.
pub fn install(rules: Rules) -> Arc<Engine> {
    let engine = Arc::new(Engine::new(rules));
    let isolated = LOCAL
        .try_with(|local| {
            let isolated = local.take().is_some();
            if isolated {
                local.replace(Some(engine.clone()));
            }
            isolated
        })
        .unwrap_or(false);
    if !isolated {
        *crate::locks::lock_or_recover(&CURRENT) = Some(engine.clone());
    }
    engine
}
