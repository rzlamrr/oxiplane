//! The decisions an engine remembers.

use std::collections::HashMap;

/// Decisions kept at most.
const MAX: usize = 20_000;
/// With more than this in use, a sweep would free too little to be worth its
/// pass, so all go.
const SWEPT_MAX: usize = MAX / 8 * 7;

/// A decision, and whether it was asked for since the last sweep.
#[derive(Clone, Copy)]
struct Known {
    hidden: bool,
    used: bool,
}

/// Decisions by dialog and text, bounded. When it is full, those nobody asked
/// for again go. The messages on screen are asked for at every redraw, so they
/// stay: forgetting them would match them all again in one frame.
#[derive(Default)]
pub(super) struct Memo(HashMap<(i64, u64), Known>);

impl Memo {
    pub(super) fn get(&mut self, key: (i64, u64)) -> Option<bool> {
        let known = self.0.get_mut(&key)?;
        known.used = true;
        Some(known.hidden)
    }

    pub(super) fn insert(&mut self, key: (i64, u64), hidden: bool) {
        if self.0.len() >= MAX {
            self.0
                .retain(|_, known| std::mem::replace(&mut known.used, false));
            if self.0.len() > SWEPT_MAX {
                self.0.clear();
            }
        }
        let used = false;
        self.0.insert(key, Known { hidden, used });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_for_stays_and_the_rest_goes() {
        let mut memo = Memo::default();
        memo.insert((1, 0), true);
        memo.insert((2, 0), false);
        for text in 1..=5 * MAX as u64 {
            memo.insert((1, text), text % 2 == 0);
            assert_eq!(memo.get((1, 0)), Some(true), "after {text}");
            assert!(memo.0.len() <= MAX);
        }
        assert_eq!(memo.get((2, 0)), None, "never asked for");
        assert_eq!(memo.get((1, 1)), None, "long ago");
    }

    #[test]
    fn it_stays_bounded_when_everything_is_in_use() {
        let mut memo = Memo::default();
        for text in 0..3 * MAX as u64 {
            memo.insert((1, text), true);
            assert_eq!(memo.get((1, text)), Some(true));
            assert!(memo.0.len() <= MAX);
        }
    }
}
