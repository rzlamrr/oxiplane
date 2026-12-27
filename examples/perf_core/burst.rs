//! A thousand updates that arrive at once for two accounts, taken in as the
//! app does it: a turn per account and a time limit per turn
//! (`src/ui/notifications`, `src/ui/background_accounts`).

use crate::account::{Feed, group, message, new_message, signed_in, text};
use oxi::connect::{ConnectDriver, RecordingSender, prepare_connect};
use oxi::credentials::TelegramCredentials;
use oxi::ids::{AccountKey, ChatId};
use oxi::platform::MemorySecretStore;
use oxi::state::Session;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::fmt::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const EVENTS: i64 = 1_000;
const CHATS: i64 = 20;
const ROWS: i64 = 60;
/// The app's `INGEST_BUDGET` of the account on screen and of the others.
const ON_SCREEN: Duration = Duration::from_millis(8);
const BACKGROUND: Duration = Duration::from_millis(4);

type Driver = ConnectDriver<Arc<RecordingSender>>;

fn chat_id(chat: i64) -> i64 {
    -1_000_000_000_001 - chat
}

/// Event `number`: a new message, an edit, a reaction or a deletion, in this
/// order. Every edit, reaction and deletion names a message that is there.
fn event(number: i64) -> Value {
    let round = number / 4;
    let chat = chat_id(round % CHATS);
    let old = 1 + round / CHATS;
    match number % 4 {
        0 => new_message(message(chat, 1_000 + number, 5, 0, text("A new message"))),
        1 => json!({"@type": "updateMessageContent", "chat_id": chat, "message_id": old + 20,
            "new_content": text(&format!("Edited {number}"))}),
        2 => json!({"@type": "updateMessageInteractionInfo", "chat_id": chat,
            "message_id": old + 40, "interaction_info": {"@type": "messageInteractionInfo",
                "view_count": 0, "forward_count": 0, "reply_info": null,
                "reactions": {"@type": "messageReactions", "are_tags": false,
                    "paid_reactors": [], "can_get_added_reactions": false,
                    "reactions": [{"@type": "messageReaction",
                        "type": {"@type": "reactionTypeEmoji", "emoji": "👍"},
                        "total_count": number, "is_chosen": false, "used_sender_id": null,
                        "recent_sender_ids": []}]}}}),
        _ => json!({"@type": "updateDeleteMessages", "chat_id": chat, "message_ids": [old],
            "is_permanent": true, "from_cache": false}),
    }
}

fn driver(feed: &Feed, root: &Path, account: AccountKey) -> Driver {
    let credentials = TelegramCredentials {
        api_id: 1,
        api_hash: "0".repeat(32),
    };
    let Ok(prepared) = prepare_connect(
        root,
        account.clone(),
        &MemorySecretStore::new(),
        &credentials,
    ) else {
        panic!("the synthetic account could not be prepared");
    };
    let mut session = feed.session(account);
    session.keep_all_histories();
    let mut driver = ConnectDriver::new(
        session,
        Arc::new(RecordingSender::new()),
        credentials,
        prepared,
    );
    driver.ingest(feed.parse(&signed_in())).unwrap();
    for chat in 0..CHATS {
        let id = chat_id(chat);
        driver.ingest(feed.parse(&group(id, chat + 1))).unwrap();
        driver.session.open_chat(ChatId(id));
        for row in 1..=ROWS {
            let sent = message(id, row, 5, 0, text(&format!("Message {row}")));
            driver.ingest(feed.parse(&new_message(sent))).unwrap();
        }
    }
    driver
}

/// The messages of every chat in order, so any lost, doubled or reordered
/// update changes it.
fn digest(session: &Session) -> (String, usize) {
    let mut hash = Sha256::new();
    let mut messages = 0;
    for chat in 0..CHATS {
        let Some(history) = session.histories.get(&chat_id(chat)) else {
            continue;
        };
        for (id, row) in history.messages.iter() {
            messages += 1;
            let line = format!(
                "{chat} {id} {} {} {:?} {:?}\n",
                row.date,
                row.extras.deleted_at > 0,
                row.content,
                row.interaction_info
            );
            hash.update(line.as_bytes());
        }
    }
    let mut hex = String::new();
    for byte in hash.finalize() {
        let _ = write!(hex, "{byte:02x}");
    }
    (hex, messages)
}

pub fn run() -> Value {
    let held = crate::heap::held();
    let feed = Feed::new();
    let root = oxi::scratch::unique_dir("oxi-perf-burst");
    let mut accounts: Vec<Driver> = ["primary", "second"]
        .into_iter()
        .filter_map(AccountKey::new)
        .map(|account| driver(&feed, &root.join(account.to_string()), account))
        .collect();
    let updates: Vec<Value> = (0..EVENTS).map(event).collect();
    // The receive thread's part: TDLib's text into owned updates.
    let parse = Instant::now();
    let mut queues: Vec<VecDeque<_>> = accounts
        .iter()
        .map(|_| updates.iter().map(|update| feed.parse(update)).collect())
        .collect();
    let parse_ms = parse.elapsed().as_secs_f64() * 1000.;

    let arrived = Instant::now();
    let mut turns = Vec::new();
    while queues.iter().any(|queue| !queue.is_empty()) {
        let depth: usize = queues.iter().map(VecDeque::len).sum();
        let oldest_ms = arrived.elapsed().as_secs_f64() * 1000.;
        let turn = Instant::now();
        for (index, (driver, queue)) in accounts.iter_mut().zip(&mut queues).enumerate() {
            let budget = if index == 0 { ON_SCREEN } else { BACKGROUND };
            let started = Instant::now();
            driver.begin_batch();
            while let Some(update) = queue.pop_front() {
                driver.ingest(update).unwrap();
                if started.elapsed() >= budget {
                    break;
                }
            }
            if index == 0 {
                driver.end_batch().unwrap();
            } else {
                driver.end_offscreen_batch();
            }
        }
        turns.push(json!({"depth": depth, "oldest_ms": oldest_ms,
            "ms": turn.elapsed().as_secs_f64() * 1000.}));
    }
    let total_ms = arrived.elapsed().as_secs_f64() * 1000.;
    drop((queues, updates));
    let held_bytes = crate::heap::held().saturating_sub(held);
    let ends: Vec<_> = accounts
        .iter()
        .map(|driver| digest(&driver.session))
        .collect();
    json!({
        "events": EVENTS, "accounts": accounts.len(), "parse_ms": parse_ms,
        "total_ms": total_ms, "held_bytes": held_bytes, "turns": turns,
        "digests": ends.iter().map(|end| end.0.clone()).collect::<Vec<_>>(),
        "messages": ends.iter().map(|end| end.1).collect::<Vec<_>>(),
    })
}
