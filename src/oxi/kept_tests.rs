use super::*;
use crate::diagnostics::{DiagnosticSink, MemorySink};
use crate::ids::AccountKey;
use crate::oxi::prefs::isolate_for_tests;
use crate::oxi::{OxiPrefs, set_shared_prefs};
use crate::telegram::client::copy_and_parse;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

const ALICE: ChatId = ChatId(7);

struct Keeper {
    session: Session,
    seq: AtomicU64,
    sink: Arc<dyn DiagnosticSink>,
}

impl Keeper {
    /// Alice's chat (7) open with messages 58, 59 and 60: the whole chat.
    fn with_open_chat(prefs: OxiPrefs) -> Self {
        let mut keeper = Self::with_chat(prefs);
        keeper.session.open_chat(ALICE);
        keeper.load_page(&[58, 59, 60]);
        keeper
    }

    /// Alice's chat known, nothing of it loaded.
    fn with_chat(prefs: OxiPrefs) -> Self {
        isolate_for_tests();
        set_shared_prefs(prefs);
        let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
        let mut keeper = Self {
            session: Session::new(AccountKey::primary(), sink.clone()),
            seq: AtomicU64::new(0),
            sink,
        };
        keeper.chat(ALICE.0, r#"{"@type":"chatTypePrivate","user_id":7}"#);
        keeper
    }

    fn chat(&mut self, id: i64, kind: &str) {
        self.apply(&format!(
            r#"{{"@type":"updateNewChat","chat":{{"id":{id},"title":"A","type":{kind},"unread_count":0,"last_message":{}}}}}"#,
            message(id, 60, "m60", "")
        ));
    }

    fn apply(&mut self, json: &str) {
        let owned = copy_and_parse(json, &self.seq, &self.sink).unwrap();
        self.session.apply(owned);
    }

    fn load_page(&mut self, ids: &[i64]) {
        let extra = self
            .session
            .request(RequestPurpose::GetHistory, Some(ALICE));
        let messages: Vec<String> = ids
            .iter()
            .rev()
            .map(|id| message(ALICE.0, *id, &format!("m{id}"), ""))
            .collect();
        self.apply(&format!(
            r#"{{"@type":"messages","@extra":"{}","total_count":{},"messages":[{}]}}"#,
            extra.0,
            ids.len(),
            messages.join(",")
        ));
    }

    fn arrives(&mut self, chat: i64, id: i64, text: &str, extra: &str) {
        self.apply(&format!(
            r#"{{"@type":"updateNewMessage","message":{}}}"#,
            message(chat, id, text, extra)
        ));
    }

    fn deleted(&mut self, chat: i64, ids: &[i64], permanent: bool) {
        self.apply(&format!(
            r#"{{"@type":"updateDeleteMessages","chat_id":{chat},"message_ids":{ids:?},"is_permanent":{permanent},"from_cache":{}}}"#,
            !permanent
        ));
    }

    fn edited(&mut self, id: i64, text: &str) {
        self.apply(&format!(
            r#"{{"@type":"updateMessageContent","chat_id":7,"message_id":{id},"new_content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"{text}","entities":[]}}}}}}"#
        ));
    }

    /// The loaded rows, each with whether it is marked deleted.
    fn rows(&self) -> Vec<(i64, bool)> {
        self.session
            .histories
            .get(&ALICE.0)
            .map(|history| {
                history
                    .messages
                    .values()
                    .map(|row| (row.id.0, row.is_deleted()))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn versions(&self, id: i64) -> Vec<&str> {
        self.session
            .oxi
            .versions(ALICE, MessageId(id))
            .iter()
            .map(|version| version.text.as_str())
            .collect()
    }
}

fn message(chat: i64, id: i64, text: &str, extra: &str) -> String {
    format!(
        r#"{{"@type":"message","id":{id},"chat_id":{chat},"is_outgoing":false,"date":1700000000,{extra}"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"{text}","entities":[]}}}}}}"#
    )
}

#[test]
fn a_message_someone_deletes_stays_and_is_marked() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs::default());
    keeper.deleted(7, &[59], true);
    assert_eq!(keeper.rows(), [(58, false), (59, true), (60, false)]);
    let row = keeper.session.loaded_message(ALICE, MessageId(59)).unwrap();
    assert!(
        !row.can_react() && !row.can_pin(),
        "Telegram has it no more"
    );
}

#[test]
fn with_the_switch_off_a_deleted_message_goes() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs {
        keep_deleted: false,
        ..OxiPrefs::default()
    });
    keeper.deleted(7, &[59], true);
    assert_eq!(keeper.rows(), [(58, false), (60, false)]);
}

#[test]
fn a_bots_deleted_message_is_kept_only_when_asked_for() {
    for keep_from_bots in [false, true] {
        let mut keeper = Keeper::with_open_chat(OxiPrefs {
            keep_from_bots,
            ..OxiPrefs::default()
        });
        keeper.apply(
            r#"{"@type":"updateUser","user":{"id":7,"first_name":"Bot","type":{"@type":"userTypeBot"}}}"#,
        );
        keeper.deleted(7, &[59], true);
        let kept = keeper.rows().contains(&(59, true));
        assert_eq!(kept, keep_from_bots);
        assert_eq!(keeper.rows().len(), if keep_from_bots { 3 } else { 2 });
    }
}

#[test]
fn a_kept_message_returns_when_its_page_loads_again() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs::default());
    keeper.deleted(7, &[59], true);
    keeper.session.histories.remove(&ALICE.0);
    keeper.load_page(&[58, 60]);
    assert_eq!(keeper.rows(), [(58, false), (59, true), (60, false)]);
}

#[test]
fn a_kept_message_outside_the_loaded_part_waits_for_it() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs::default());
    keeper.deleted(7, &[58], true);
    keeper.session.histories.remove(&ALICE.0);
    keeper.load_page(&[59, 60]);
    assert_eq!(
        keeper.rows(),
        [(59, false), (60, false)],
        "older messages may still load between 58 and 59"
    );
    keeper.load_page(&[50, 57, 59, 60]);
    assert!(keeper.rows().contains(&(58, true)), "{:?}", keeper.rows());
}

#[test]
fn a_message_deleted_in_a_chat_nobody_opened_is_kept() {
    let mut keeper = Keeper::with_chat(OxiPrefs::default());
    keeper.arrives(7, 61, "gone soon", "");
    keeper.deleted(7, &[61], true);
    assert!(keeper.session.oxi.is_kept(ALICE, MessageId(61)));
}

#[test]
fn your_own_deletion_is_not_kept() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs::default());
    let request = keeper
        .session
        .request(RequestPurpose::DeleteMessages, Some(ALICE));
    keeper
        .session
        .oxi
        .note_own_delete(request, ALICE, &[MessageId(59)]);
    keeper.deleted(7, &[59], true);
    assert_eq!(keeper.rows(), [(58, false), (60, false)]);
    assert!(!keeper.session.oxi.is_kept(ALICE, MessageId(59)));
}

#[test]
fn clearing_a_chat_yourself_keeps_nothing() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs::default());
    keeper
        .session
        .request(RequestPurpose::DeleteChatHistory, Some(ALICE));
    keeper.deleted(7, &[58, 59, 60], true);
    assert_eq!(keeper.rows(), []);
}

#[test]
fn a_refused_deletion_is_not_your_own() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs::default());
    let request = keeper
        .session
        .request(RequestPurpose::DeleteMessages, Some(ALICE));
    keeper
        .session
        .oxi
        .note_own_delete(request, ALICE, &[MessageId(59)]);
    keeper.apply(&format!(
        r#"{{"@type":"error","@extra":"{}","code":400,"message":"MESSAGE_DELETE_FORBIDDEN"}}"#,
        request.0
    ));
    keeper.deleted(7, &[59], true);
    assert!(keeper.session.oxi.is_kept(ALICE, MessageId(59)));
}

#[test]
fn clearing_a_chat_drops_what_was_kept_before() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs::default());
    keeper.edited(59, "second");
    keeper.deleted(7, &[59], true);
    let request = keeper
        .session
        .request(RequestPurpose::DeleteChatHistory, Some(ALICE));
    keeper.deleted(7, &[58, 60], true);
    keeper.apply(&format!(r#"{{"@type":"ok","@extra":"{}"}}"#, request.0));
    assert_eq!(keeper.rows(), []);
    assert!(keeper.versions(59).is_empty());
    keeper.load_page(&[]);
    assert_eq!(keeper.rows(), [], "nothing comes back");
}

#[test]
fn a_page_asked_for_before_the_deletion_does_not_unmark_it() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs::default());
    keeper.deleted(7, &[59], true);
    keeper.load_page(&[58, 59, 60]);
    assert_eq!(keeper.rows(), [(58, false), (59, true), (60, false)]);
}

/// A comment thread of Alice's group (7) from message 58.
fn open_thread(keeper: &mut Keeper) {
    let mut history = TopicHistory::default();
    history.mark_complete();
    let request = keeper.session.begin_thread(ALICE, MessageId(58));
    keeper.apply(&format!(
        r#"{{"@type":"messageThreadInfo","@extra":"{}","chat_id":7,"message_thread_id":58,"reply_info":{{"@type":"messageReplyInfo","reply_count":2,"recent_replier_ids":[],"last_read_inbox_message_id":0,"last_read_outbox_message_id":0,"last_message_id":72}},"unread_message_count":0,"messages":[{}]}}"#,
        request.0,
        message(7, 58, "root", "")
    ));
    let thread = keeper.session.threads.thread.as_mut().unwrap();
    thread.history = history;
    for id in [70, 71, 72] {
        thread.history.messages.insert(id, comment(id));
    }
}

fn comment(id: i64) -> HistoryMessage {
    let json = message(
        7,
        id,
        &format!("c{id}"),
        r#""topic_id":{"@type":"messageTopicThread","message_thread_id":58},"#,
    );
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    crate::state::history_message(
        crate::telegram::envelope::parse_message(&value).unwrap(),
        false,
    )
}

#[test]
fn a_comment_thread_keeps_deleted_comments_and_earlier_texts() {
    let mut keeper = Keeper::with_chat(OxiPrefs::default());
    open_thread(&mut keeper);
    keeper.edited(71, "changed");
    assert_eq!(keeper.versions(71), ["c71"], "loaded in the thread alone");

    keeper.deleted(7, &[71], true);
    let marked = |keeper: &Keeper| {
        let thread = keeper.session.threads.thread.as_ref().unwrap();
        thread
            .history
            .messages
            .get(&71)
            .map(HistoryMessage::is_deleted)
    };
    assert_eq!(marked(&keeper), Some(true));
    let thread = keeper.session.threads.thread.as_mut().unwrap();
    thread.history.messages.remove(&71);
    keeper.session.restore_kept_in_threads();
    assert_eq!(marked(&keeper), Some(true), "back after a reload");
}

#[test]
fn a_message_that_only_left_the_cache_is_not_marked() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs::default());
    keeper.deleted(7, &[59], false);
    assert!(!keeper.session.oxi.is_kept(ALICE, MessageId(59)));
}

#[test]
fn messages_meant_to_disappear_are_never_kept() {
    let mut keeper = Keeper::with_chat(OxiPrefs::default());
    keeper.arrives(7, 61, "a day", r#""auto_delete_in":86400.0,"#);
    keeper.arrives(
        7,
        62,
        "a minute",
        r#""self_destruct_type":{"@type":"messageSelfDestructTypeTimer","self_destruct_time":60},"#,
    );
    keeper.deleted(7, &[61, 62], true);
    assert!(!keeper.session.oxi.is_kept(ALICE, MessageId(61)));
    assert!(!keeper.session.oxi.is_kept(ALICE, MessageId(62)));
}

#[test]
fn secret_chats_keep_neither_messages_nor_edits() {
    let mut keeper = Keeper::with_chat(OxiPrefs::default());
    keeper.chat(
        -9,
        r#"{"@type":"chatTypeSecret","secret_chat_id":9,"user_id":7}"#,
    );
    keeper.arrives(-9, 61, "secret", "");
    assert!(
        keeper.session.oxi.recent.map.is_empty(),
        "no copy of its text"
    );
    keeper.apply(
        r#"{"@type":"updateMessageContent","chat_id":-9,"message_id":61,"new_content":{"@type":"messageText","text":{"@type":"formattedText","text":"changed","entities":[]}}}"#,
    );
    assert!(
        keeper
            .session
            .oxi
            .versions(ChatId(-9), MessageId(61))
            .is_empty()
    );
    keeper.deleted(-9, &[61], true);
    assert!(!keeper.session.oxi.is_kept(ChatId(-9), MessageId(61)));
}

#[test]
fn removing_a_kept_copy_takes_it_off_the_screen_for_good() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs::default());
    keeper.deleted(7, &[59], true);
    let others = keeper
        .session
        .forget_kept_messages(ALICE, &[MessageId(58), MessageId(59)]);
    assert_eq!(others, [MessageId(58)], "58 is still on Telegram");
    assert_eq!(keeper.rows(), [(58, false), (60, false)]);
    keeper.load_page(&[58, 60]);
    assert_eq!(keeper.rows(), [(58, false), (60, false)]);
}

#[test]
fn every_earlier_text_is_kept_once() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs::default());
    keeper.edited(59, "second");
    keeper.edited(59, "second");
    keeper.edited(59, "third");
    assert_eq!(keeper.versions(59), ["m59", "second"]);
}

#[test]
fn an_edit_in_a_chat_nobody_opened_is_kept_too() {
    let mut keeper = Keeper::with_chat(OxiPrefs {
        keep_deleted: false,
        ..OxiPrefs::default()
    });
    keeper.arrives(7, 61, "first", "");
    keeper.edited(61, "second");
    keeper.edited(61, "third");
    assert_eq!(keeper.versions(61), ["first", "second"]);
}

#[test]
fn with_the_switch_off_no_earlier_text_is_kept() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs {
        keep_edits: false,
        ..OxiPrefs::default()
    });
    keeper.edited(59, "second");
    assert!(keeper.versions(59).is_empty());
}

#[test]
fn a_full_store_drops_its_oldest_entry() {
    let mut store = Bounded::new(2);
    for id in 1..=3 {
        store.insert((7, id), id);
    }
    store.insert((7, 2), 20);
    assert_eq!(store.of_chat(ALICE).copied().collect::<Vec<_>>(), [20, 3]);
    let mut taken = Vec::new();
    for _ in 0..2 {
        store.remove_all([(7, 2)], |_, value| taken.push(value));
    }
    assert_eq!(taken, [20]);
    assert_eq!(store.order, [(7, 3)]);
}

#[test]
fn removing_many_keeps_the_order_of_the_rest() {
    let mut store = Bounded::new(4);
    for id in [5, 1, 4, 2] {
        store.insert((7, id), id);
    }
    let before = store.changes;
    store.remove_all([(7, 9), (8, 1)], |_, _| {});
    assert_eq!(store.changes, before, "nothing was here to take");
    store.remove_all([(7, 1), (7, 9), (7, 2), (7, 1)], |_, _| {});
    assert_ne!(store.changes, before);
    assert_eq!(store.order, [(7, 5), (7, 4)]);
    for id in [1, 6, 7] {
        store.insert((7, id), id);
    }
    assert_eq!(
        store.order,
        [(7, 4), (7, 1), (7, 6), (7, 7)],
        "5 was oldest"
    );
    assert_eq!(store.map.len(), 4);
}

/// One update names your own deletions and someone else's.
#[test]
fn only_the_others_deletions_in_one_update_are_kept() {
    let mut keeper = Keeper::with_open_chat(OxiPrefs::default());
    let request = keeper.session.request(RequestPurpose::GetHistory, None);
    keeper
        .session
        .oxi
        .note_own_delete(request, ALICE, &[MessageId(59)]);
    keeper.deleted(ALICE.0, &[58, 59, 60], true);
    assert_eq!(keeper.rows(), [(58, true), (60, true)]);
    assert_eq!(keeper.session.oxi.kept_counts(), (2, 0));
}
