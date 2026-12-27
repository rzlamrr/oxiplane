//! Synthetic sessions and TDLib updates.

use oxi::diagnostics::{DiagnosticSink, MemorySink};
use oxi::ids::AccountKey;
use oxi::state::Session;
use oxi::telegram::client::{OwnedEnvelope, copy_and_parse};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

pub const DATE: i64 = 1_790_000_000;

pub struct Feed {
    sink: Arc<dyn DiagnosticSink>,
    seq: AtomicU64,
}

impl Feed {
    pub fn new() -> Self {
        Self {
            sink: Arc::new(MemorySink::new()),
            seq: AtomicU64::new(0),
        }
    }

    pub fn session(&self, account: AccountKey) -> Session {
        Session::new(account, self.sink.clone())
    }

    pub fn parse(&self, update: &Value) -> OwnedEnvelope {
        copy_and_parse(&update.to_string(), &self.seq, &self.sink).unwrap()
    }

    pub fn apply(&self, session: &mut Session, update: &Value) {
        session.apply(self.parse(update));
    }
}

pub fn signed_in() -> Value {
    json!({"@type": "updateAuthorizationState",
        "authorization_state": {"@type": "authorizationStateReady"}})
}

pub fn text(text: &str) -> Value {
    json!({"@type": "messageText",
        "text": {"@type": "formattedText", "text": text, "entities": []}})
}

pub fn message(chat: i64, id: i64, sender: i64, album: i64, content: Value) -> Value {
    json!({"@type": "message", "id": id, "chat_id": chat, "is_outgoing": false,
        "sender_id": {"@type": "messageSenderUser", "user_id": sender},
        "date": DATE + id, "media_album_id": album.to_string(), "content": content})
}

pub fn new_message(message: Value) -> Value {
    json!({"@type": "updateNewMessage", "message": message})
}

pub fn group(id: i64, number: i64) -> Value {
    json!({"@type": "updateNewChat", "chat": {"id": id, "title": format!("Group {number}"),
        "type": {"@type": "chatTypeSupergroup", "supergroup_id": number, "is_channel": false},
        "unread_count": 0}})
}
