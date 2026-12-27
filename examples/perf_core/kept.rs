//! Saving, clearing and reading back the messages an account keeps after
//! their deletion.

use crate::account::{Feed, group, message, new_message, signed_in, text};
use crate::heap::measure;
use oxi::ids::AccountKey;
use oxi::oxi::kept_store::probe;
use oxi::oxi::{OxiPrefs, set_shared_prefs};
use oxi::platform::DatabaseKey;
use oxi::state::Session;
use serde_json::{Value, json};

const CHAT: i64 = -1_000_000_000_001;
/// The store holds 5,000 messages and 8 MiB; the last size nears both.
const SIZES: [(&str, i64); 3] = [("empty", 0), ("half", 2_500), ("near_limit", 5_000)];
const TEXT_CHARS: usize = 1_300;
/// Deleted together, well below what an account remembers of new messages.
const TOGETHER: i64 = 500;

fn session(feed: &Feed) -> Session {
    let mut session = feed.session(AccountKey::primary());
    feed.apply(&mut session, &signed_in());
    feed.apply(&mut session, &group(CHAT, 1));
    session
}

/// `count` messages arrive and are deleted; every tenth was edited before.
fn fill(feed: &Feed, session: &mut Session, count: i64) {
    let mut first = 1;
    while first <= count {
        let ids: Vec<i64> = (first..(first + TOGETHER).min(count + 1)).collect();
        for id in &ids {
            let word = format!("sample{} ", id % 97);
            let words = text(&word.repeat(TEXT_CHARS / word.len()));
            feed.apply(session, &new_message(message(CHAT, *id, 5, 0, words)));
            if id % 10 == 0 {
                feed.apply(
                    session,
                    &json!({"@type": "updateMessageContent", "chat_id": CHAT, "message_id": id,
                        "new_content": text(&word.repeat(TEXT_CHARS / word.len() - 1))}),
                );
            }
        }
        feed.apply(
            session,
            &json!({"@type": "updateDeleteMessages", "chat_id": CHAT, "message_ids": ids,
                "is_permanent": true, "from_cache": false}),
        );
        first += TOGETHER;
    }
}

pub fn run() -> Value {
    set_shared_prefs(OxiPrefs {
        keep_deleted: true,
        keep_edits: true,
        save_kept: true,
        ..OxiPrefs::default()
    });
    let mut sizes = serde_json::Map::new();
    for (name, count) in SIZES {
        let feed = Feed::new();
        let mut before = session(&feed);
        fill(&feed, &mut before, count);
        let mut after = session(&feed);
        let folder = oxi::scratch::unique_dir("oxi-perf-kept");
        let mut steps = serde_json::Map::new();
        let trip = probe::round_trip(
            &before,
            &mut after,
            &folder,
            &DatabaseKey::generate(),
            |step, run| {
                steps.insert(step.to_string(), measure(run));
            },
        )
        .unwrap();
        steps.insert("remove_all".into(), measure(|| before.forget_all_kept()));
        let (kept, edited) = after.oxi.kept_counts();
        sizes.insert(
            name.into(),
            json!({
                "steps": steps, "line_bytes": trip.line_bytes, "file_bytes": trip.file_bytes,
                "messages": [count, trip.restored_messages, kept],
                "edits": [count / 10, trip.restored_edits, edited],
                "left_after_removal": before.oxi.kept_counts().0,
            }),
        );
    }
    json!({ "sizes": sizes })
}
