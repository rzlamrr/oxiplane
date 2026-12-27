//! What a change of the message filters costs with many chats.

use crate::account::{Feed, group, message, signed_in, text};
use crate::heap::measure;
use oxi::ids::{AccountKey, ChatId, MessageId};
use oxi::oxi::filters::{Engine, RegexFilter, Rules};
use oxi::state::Session;
use serde_json::{Value, json};
use std::sync::Arc;

const GROUPS: i64 = -1_000_000_000_000;
const PREVIEW_CHARS: usize = 2_000;
/// Every tenth chat's last message is from this person, who is blocked.
const BLOCKED: i64 = 900;

fn words(number: i64) -> String {
    let word = format!("sample{} ", number % 97);
    // Every 50th preview matches the rules, at its end.
    let end = if number % 50 == 0 { "casino" } else { "coffee" };
    let mut text = word.repeat((PREVIEW_CHARS - end.len()) / word.len());
    text.push_str(end);
    text
}

/// The last message of chat `number`: a text, or a picture of an album.
fn last(number: i64) -> Value {
    let chat = GROUPS - number;
    let sender = if number % 10 == 0 { BLOCKED } else { 5 };
    if number % 4 != 0 {
        return message(chat, 1, sender, 0, text(&words(number)));
    }
    let picture = json!({"@type": "messagePhoto",
        "photo": {"@type": "photo", "has_stickers": false, "sizes": []},
        "caption": {"@type": "formattedText", "text": words(number), "entities": []},
        "has_spoiler": false, "is_secret": false});
    message(chat, 1, sender, 7_000 + number, picture)
}

fn rules(pattern: &str) -> Arc<Engine> {
    Arc::new(Engine::new(Rules {
        enabled: true,
        enabled_in_chats: true,
        hide_from_blocked: true,
        filters: vec![
            RegexFilter::new(pattern, None),
            RegexFilter::new("lottery|jackpot", None),
        ],
        ..Rules::default()
    }))
}

fn session(feed: &Feed, chats: i64) -> Session {
    let mut session = feed.session(AccountKey::primary());
    feed.apply(&mut session, &signed_in());
    for number in 1..=chats {
        let id = GROUPS - number;
        feed.apply(&mut session, &group(id, number));
        feed.apply(
            &mut session,
            &json!({"@type": "updateChatLastMessage", "chat_id": id,
                "last_message": last(number), "positions": []}),
        );
    }
    feed.apply(
        &mut session,
        &json!({"@type": "updateNewChat", "chat": {"id": BLOCKED, "title": "Blocked",
            "type": {"@type": "chatTypePrivate", "user_id": BLOCKED}, "unread_count": 0}}),
    );
    session
}

fn hidden(session: &Session) -> usize {
    session
        .chats
        .values()
        .filter(|chat| chat.last_hidden())
        .count()
}

fn block(feed: &Feed, session: &mut Session, blocked: bool) {
    let list = blocked.then(|| json!({"@type": "blockListMain"}));
    feed.apply(
        session,
        &json!({"@type": "updateChatBlockList", "chat_id": BLOCKED, "block_list": list}),
    );
}

pub fn run() -> Value {
    let mut sizes = serde_json::Map::new();
    for chats in [100, 1_000, 10_000] {
        let feed = Feed::new();
        let mut session = session(&feed, chats);
        let one = ChatId(GROUPS - 1);
        let rules_on = measure(|| session.set_message_filters(rules("casino")));
        let hidden_by_rules = hidden(&session);
        let block_one = measure(|| block(&feed, &mut session, true));
        let hidden_with_blocked = hidden(&session);
        let rules_changed = measure(|| session.set_message_filters(rules("coffee")));
        let hidden_after_change = hidden(&session);
        let show_one = measure(|| session.show_hidden_messages(one, true));
        let hide_one = measure(|| session.hide_messages(one, &[MessageId(1)], true));
        sizes.insert(
            chats.to_string(),
            json!({
                "steps": {"rules_on": rules_on, "block_one": block_one,
                    "rules_changed": rules_changed, "show_one": show_one, "hide_one": hide_one},
                "hidden": [hidden_by_rules, hidden_with_blocked, hidden_after_change],
            }),
        );
    }
    json!({ "chats": sizes })
}
