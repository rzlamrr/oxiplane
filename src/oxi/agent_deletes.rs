//! Messages an agent tool is deleting for the user. Its requests go to
//! TDLib beside the driver, so the session can't note them itself
//! (`OxiState::note_own_delete`).
use crate::ids::{AccountKey, ChatId, MessageId};
use crate::locks::lock_or_recover;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

type Key = (AccountKey, ChatId, MessageId);

static ASKED: LazyLock<Mutex<HashSet<Key>>> = LazyLock::new(Mutex::default);

/// The messages `request` deletes, when it is a `deleteMessages`.
fn named(account: &AccountKey, request: &Value) -> Vec<Key> {
    if request.get("@type").and_then(Value::as_str) != Some("deleteMessages") {
        return Vec::new();
    }
    let Some(chat) = request.get("chat_id").and_then(Value::as_i64) else {
        return Vec::new();
    };
    request
        .get("message_ids")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_i64)
        .map(|id| (account.clone(), ChatId(chat), MessageId(id)))
        .collect()
}

/// Run an agent's request; the messages it deletes count as the user's own
/// deletions, unless it fails.
pub(crate) fn noting<T, E>(
    account: &AccountKey,
    request: Value,
    call: impl FnOnce(Value) -> Result<T, E>,
) -> Result<T, E> {
    let keys = named(account, &request);
    lock_or_recover(&ASKED).extend(keys.iter().cloned());
    let result = call(request);
    if result.is_err() {
        let mut asked = lock_or_recover(&ASKED);
        for key in &keys {
            asked.remove(key);
        }
    }
    result
}

/// Whether an agent asked for this deletion. The answer is given once.
pub(super) fn take(account: &AccountKey, chat_id: ChatId, message_id: MessageId) -> bool {
    lock_or_recover(&ASKED).remove(&(account.clone(), chat_id, message_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_delete_that_went_out_is_noted_once_and_a_failed_one_is_not() {
        let account = AccountKey("oxi-agent-deletes".into());
        let request = json!({"@type": "deleteMessages", "chat_id": 7, "message_ids": [1, 2]});
        let taken = |id| take(&account, ChatId(7), MessageId(id));

        let sent: Result<(), ()> = noting(&account, request.clone(), |_| Ok(()));
        assert_eq!(sent, Ok(()));
        assert!(taken(1) && taken(2));
        assert!(!taken(1), "once");

        let refused: Result<(), ()> = noting(&account, request, |_| Err(()));
        assert_eq!(refused, Err(()));
        assert!(!taken(1));

        let other = json!({"@type": "viewMessages", "chat_id": 7, "message_ids": [1]});
        let _: Result<(), ()> = noting(&account, other, |_| Ok(()));
        assert!(!taken(1), "only deletions");
    }
}
