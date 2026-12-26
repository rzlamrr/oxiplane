//! Signing in with a bot token, and the account of a bot after it: TDLib
//! lists it no chats and serves it no history, so both come from the
//! messages it saw.
use super::super::{ConnectDriver, RecordingSender};
use super::*;
use crate::diagnostics::{DiagnosticSink, MemorySink};
use crate::ids::{ChatId, MessageId, RequestId};
use crate::platform::MemorySecretStore;
use crate::state::BotAccount;
use crate::telegram::client::copy_and_parse;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, atomic::AtomicU64};

const BOT: i64 = 777;
const ALICE: i64 = 5;
const GROUP: i64 = -1_000_000_000_010;

fn id(number: i64) -> i64 {
    number << 20
}

struct Rig {
    driver: ConnectDriver<Arc<RecordingSender>>,
    recorder: Arc<RecordingSender>,
    seq: AtomicU64,
    sink: Arc<dyn DiagnosticSink>,
    root: PathBuf,
    /// Requests before this one belong to the setup.
    from: usize,
}

impl Rig {
    fn signed_out() -> Self {
        let (_, prepared) = prepared_tmp(&MemorySecretStore::new());
        let root = prepared.paths.root.clone();
        let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
        let recorder = Arc::new(RecordingSender::new());
        let seq = AtomicU64::new(0);
        let driver = ready_driver(&recorder, prepared, &sink, &seq);
        let mut rig = Self {
            driver,
            recorder,
            seq,
            sink,
            root,
            from: 0,
        };
        rig.auth("authorizationStateWaitPhoneNumber");
        rig.from = rig.recorder.snapshot().len();
        rig
    }

    /// Signed in as the bot; TDLib names it before it says Ready.
    fn bot() -> Self {
        let mut rig = Self::signed_out();
        rig.name_the_bot();
        rig.from = rig.recorder.snapshot().len();
        rig.auth("authorizationStateReady");
        rig
    }

    fn name_the_bot(&mut self) {
        self.ingest(json!({"@type":"updateOption","name":"my_id",
            "value":{"@type":"optionValueInteger","value":BOT.to_string()}}));
        self.ingest(json!({"@type":"updateUser","user":{"@type":"user","id":BOT,
            "first_name":"Helper","last_name":"","type":{"@type":"userTypeBot"}}}));
    }

    fn auth(&mut self, state: &str) {
        self.ingest(json!({"@type":"updateAuthorizationState",
            "authorization_state":{"@type":state}}));
    }

    fn ingest(&mut self, json: Value) {
        self.driver
            .ingest(copy_and_parse(&json.to_string(), &self.seq, &self.sink).unwrap())
            .unwrap();
    }

    fn chats(&mut self) {
        self.ingest(
            json!({"@type":"updateNewChat","chat":{"id":ALICE,"title":"Alice",
            "type":{"@type":"chatTypePrivate","user_id":ALICE},"unread_count":0}}),
        );
        self.ingest(
            json!({"@type":"updateNewChat","chat":{"id":GROUP,"title":"Team",
            "type":{"@type":"chatTypeSupergroup","supergroup_id":10,"is_channel":false},
            "unread_count":0}}),
        );
    }

    fn message(chat: i64, number: i64, date: i32, text: &str) -> Value {
        json!({"@type":"message","id":id(number),"chat_id":chat,"date":date,"is_outgoing":false,
            "sender_id":{"@type":"messageSenderUser","user_id":ALICE},
            "content":{"@type":"messageText",
                "text":{"@type":"formattedText","text":text,"entities":[]}}})
    }

    fn receive(&mut self, chat: i64, number: i64, date: i32, text: &str) {
        self.ingest(json!({"@type":"updateNewMessage",
            "message":Self::message(chat, number, date, text)}));
    }

    fn sent(&self, ty: &str) -> Vec<Value> {
        self.recorder
            .snapshot()
            .into_iter()
            .skip(self.from)
            .map(|json| serde_json::from_str::<Value>(&json).unwrap())
            .filter(|value| value["@type"] == ty)
            .collect()
    }

    fn answer(&mut self, request: RequestId, messages: Vec<Value>) {
        self.ingest(json!({"@type":"messages","@extra":request.as_extra(),
            "total_count":messages.len(),"messages":messages}));
    }

    fn order(&self) -> Vec<i64> {
        let chats = self.driver.session.ordered_chats();
        chats.into_iter().map(|chat| chat.id.0).collect()
    }

    fn unread(&self, chat: i64) -> i32 {
        self.driver.session.chats.get(&chat).unwrap().unread_count
    }

    fn preview(&self, chat: i64) -> Option<String> {
        let chat = self.driver.session.chats.get(&chat).unwrap();
        chat.last.as_ref().map(|last| last.text.clone())
    }
}

fn error(rig: &Rig) -> String {
    let error = rig.driver.session.auth_state.last_auth_error;
    error.unwrap().user_message()
}

#[test]
fn a_bot_token_signs_in_and_a_refused_one_can_be_corrected() {
    let mut rig = Rig::signed_out();
    for wrong in [
        "",
        "  ",
        "123",
        "abc:def",
        ":x",
        "12:",
        "12:a b",
        "+15551234567",
    ] {
        assert!(rig.driver.submit_bot_token(wrong).is_err(), "{wrong:?}");
    }
    assert!(rig.sent("checkAuthenticationBotToken").is_empty());

    let first = rig.driver.submit_bot_token(" 12:AB_c-9 \n").unwrap();
    let sent = rig.sent("checkAuthenticationBotToken");
    assert_eq!(sent[0]["token"], "12:AB_c-9");
    assert!(rig.driver.submit_bot_token("12:AB_c-9").is_err(), "one out");
    assert!(rig.driver.submit_phone("+15551234567").is_err(), "one out");

    rig.ingest(json!({"@type":"error","@extra":first.as_extra(),
        "code":400,"message":"ACCESS_TOKEN_INVALID"}));
    assert_eq!(error(&rig), "this bot token is invalid or was revoked");

    let second = rig.driver.submit_bot_token("12:other").unwrap();
    assert!(rig.driver.session.auth_state.last_auth_error.is_none());
    rig.ingest(json!({"@type":"error","@extra":second.as_extra(),
        "code":429,"message":"FLOOD_WAIT_10"}));
    assert_eq!(
        error(&rig),
        "too many bot token attempts — try again in 10 seconds"
    );
    // TDLib is back on the phone step: the other ways in still work.
    assert!(rig.driver.submit_phone("+15551234567").is_ok());
}

#[test]
fn a_token_goes_only_from_the_phone_step() {
    let mut rig = Rig::signed_out();
    rig.auth("authorizationStateWaitOtherDeviceConfirmation");
    assert!(rig.driver.submit_bot_token("12:AB").is_err());
    rig.auth("authorizationStateReady");
    assert!(rig.driver.submit_bot_token("12:AB").is_err());
}

#[test]
fn a_bot_asks_for_no_chat_list_and_a_person_does() {
    let rig = Rig::bot();
    assert!(rig.driver.session.is_bot_account());
    assert!(rig.sent("loadChats").is_empty());
    assert!(rig.sent("loadActiveStories").is_empty());
    let list = &rig.driver.session.chat_list;
    assert!(list.main_paging.is_exhausted(), "the empty list is final");

    let mut person = Rig::signed_out();
    person.auth("authorizationStateReady");
    assert!(!person.driver.session.is_bot_account());
    assert!(!person.sent("loadChats").is_empty());
}

#[test]
fn new_messages_build_the_list_with_previews_and_unread_counts() {
    let mut rig = Rig::bot();
    rig.chats();
    assert!(rig.order().is_empty());
    rig.receive(ALICE, 3, 100, "hi");
    rig.receive(GROUP, 40, 200, "standup");
    assert_eq!(rig.order(), vec![GROUP, ALICE]);
    rig.receive(ALICE, 7, 300, "are you there?");
    assert_eq!(rig.order(), vec![ALICE, GROUP]);
    assert_eq!(rig.preview(ALICE).as_deref(), Some("are you there?"));
    assert_eq!((rig.unread(ALICE), rig.unread(GROUP)), (2, 1));

    rig.driver.mark_chat_as_read(ChatId(ALICE)).unwrap();
    assert_eq!((rig.unread(ALICE), rig.unread(GROUP)), (0, 1));
    assert!(rig.sent("viewMessages").is_empty());
}

#[test]
fn a_private_history_pages_over_the_remembered_messages() {
    let mut rig = Rig::bot();
    rig.chats();
    for number in [3, 7, 9] {
        rig.receive(ALICE, number, 100, "hi");
    }
    let first = rig.driver.select_chat(ChatId(ALICE)).unwrap().unwrap();
    assert!(rig.sent("getChatHistory").is_empty());
    let asked = rig.sent("getMessages");
    assert_eq!(
        asked.last().unwrap()["message_ids"],
        json!((1..=9).rev().map(id).collect::<Vec<_>>())
    );
    // TDLib answers null for another chat's ids, and for 7, deleted.
    let answer = (1..=9)
        .rev()
        .map(|number| match number {
            9 | 3 => Rig::message(ALICE, number, 100, "hi"),
            _ => Value::Null,
        })
        .collect();
    rig.answer(first, answer);
    let rows: Vec<i64> = rig.driver.session.histories[&ALICE]
        .messages
        .keys()
        .copied()
        .collect();
    assert_eq!(rows, vec![id(3), id(9)]);

    // The next page holds nothing older: the history is complete.
    // A page asked for too soon is held: the tick sends it when it is due.
    let _ = rig.driver.fetch_history().unwrap();
    rig.driver.bot_account_tick(u64::MAX);
    let asked = rig.sent("getMessages").pop().unwrap();
    assert_eq!(asked["message_ids"], json!([id(3), id(2), id(1)]));
    let older = RequestId(asked["@extra"].as_str().unwrap().parse().unwrap());
    rig.answer(
        older,
        vec![Rig::message(ALICE, 3, 100, "hi"), Value::Null, Value::Null],
    );
    assert!(rig.driver.fetch_history().unwrap().is_none());
}

#[test]
fn a_supergroup_history_counts_down_from_the_newest_message() {
    let mut rig = Rig::bot();
    rig.chats();
    rig.receive(GROUP, 40, 200, "standup");
    rig.driver.select_chat(ChatId(GROUP)).unwrap().unwrap();
    let asked = rig.sent("getMessages");
    let ids = asked.last().unwrap()["message_ids"].as_array().unwrap();
    assert_eq!(ids.first(), Some(&json!(id(40))));
    assert!(ids.contains(&json!(id(39))), "older than the bot's first");
    assert_eq!(rig.unread(GROUP), 1, "what came before it is not unread");
}

#[test]
fn a_deleted_last_message_gives_way_to_the_one_before() {
    let mut rig = Rig::bot();
    rig.chats();
    rig.receive(ALICE, 3, 100, "first");
    rig.receive(ALICE, 7, 300, "second");
    rig.ingest(json!({"@type":"updateDeleteMessages","chat_id":ALICE,
        "message_ids":[id(7)],"is_permanent":true,"from_cache":false}));
    assert_eq!(rig.preview(ALICE), None);
    let asked = rig.sent("getMessages").pop().unwrap();
    assert_eq!(asked["message_ids"], json!([id(3)]));
    let request = RequestId(asked["@extra"].as_str().unwrap().parse().unwrap());
    rig.answer(request, vec![Rig::message(ALICE, 3, 100, "first")]);
    assert_eq!(rig.preview(ALICE).as_deref(), Some("first"));
    assert_eq!(rig.unread(ALICE), 1);
}

#[test]
fn a_restart_restores_the_chats_before_tdlib_names_the_account() {
    let mut rig = Rig::bot();
    rig.chats();
    rig.receive(ALICE, 3, 100, "hi");
    rig.receive(GROUP, 40, 200, "standup");
    rig.driver.bot_account_tick(u64::MAX);
    let kept = crate::state::load_bot_chats(&rig.root);
    assert!(kept.is_some());

    let mut next = Rig::signed_out();
    next.driver.session.bots.account = BotAccount::restored(kept);
    assert!(
        !next.driver.session.is_bot_account(),
        "not before the account is known to be that bot"
    );
    next.ingest(json!({"@type":"updateOption","name":"my_id",
        "value":{"@type":"optionValueInteger","value":BOT.to_string()}}));
    assert!(next.driver.session.is_bot_account());
    next.from = next.recorder.snapshot().len();
    next.auth("authorizationStateReady");
    assert!(next.sent("loadChats").is_empty());
    let asked = next.sent("getMessages");
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[0]["chat_id"], GROUP, "newest first");
    next.chats();
    for (ask, message) in asked.iter().zip([
        Rig::message(GROUP, 40, 200, "standup"),
        Rig::message(ALICE, 3, 100, "hi"),
    ]) {
        let request = RequestId(ask["@extra"].as_str().unwrap().parse().unwrap());
        next.answer(request, vec![message]);
    }
    assert_eq!(next.order(), vec![GROUP, ALICE]);
    assert_eq!(next.preview(ALICE).as_deref(), Some("hi"));
    assert_eq!(next.unread(ALICE), 1);
}

#[test]
fn another_account_in_the_folder_does_not_take_the_bots_chats() {
    let mut rig = Rig::bot();
    rig.chats();
    rig.receive(ALICE, 3, 100, "hi");
    rig.driver.bot_account_tick(u64::MAX);
    let kept = crate::state::load_bot_chats(&rig.root);

    let mut next = Rig::signed_out();
    next.driver.session.bots.account = BotAccount::restored(kept);
    next.ingest(json!({"@type":"updateOption","name":"my_id",
        "value":{"@type":"optionValueInteger","value":"42"}}));
    next.from = next.recorder.snapshot().len();
    next.auth("authorizationStateReady");
    assert!(!next.driver.session.is_bot_account());
    assert!(!next.sent("loadChats").is_empty());
    assert!(next.sent("getMessages").is_empty());
}

#[test]
fn a_log_out_writes_nothing_more() {
    let mut rig = Rig::bot();
    rig.driver.bot_account_tick(u64::MAX);
    crate::state::forget_bot_chats(&rig.root);
    rig.chats();
    rig.receive(ALICE, 3, 100, "hi");
    rig.driver.request_logout().unwrap();
    rig.driver.bot_account_tick(u64::MAX);
    assert!(!crate::state::has_bot_chats(&rig.root));
}

#[test]
fn a_bot_whose_chats_are_lost_is_found_out_when_the_list_fails() {
    let mut rig = Rig::signed_out();
    rig.ingest(json!({"@type":"updateOption","name":"my_id",
        "value":{"@type":"optionValueInteger","value":BOT.to_string()}}));
    rig.auth("authorizationStateReady");
    assert!(rig.sent("getMe").is_empty());
    let load = rig.sent("loadChats").pop().unwrap();
    rig.ingest(json!({"@type":"error","@extra":load["@extra"],"code":400,
        "message":"The method is not available to bots"}));
    assert_eq!(rig.sent("getMe").len(), 1);
    rig.name_the_bot();
    assert!(rig.driver.maybe_load_main_chats().unwrap().is_none());
    assert!(rig.driver.session.chat_list.main_paging.is_exhausted());
}

#[test]
fn a_view_on_screen_reads_the_chat_without_a_request() {
    let mut rig = Rig::bot();
    rig.chats();
    rig.receive(ALICE, 3, 100, "hi");
    let first = rig.driver.select_chat(ChatId(ALICE)).unwrap().unwrap();
    rig.answer(first, vec![Rig::message(ALICE, 3, 100, "hi")]);
    rig.driver
        .view_messages(ChatId(ALICE), &[MessageId(id(3))])
        .unwrap();
    assert_eq!(rig.unread(ALICE), 0);
    assert!(rig.sent("viewMessages").is_empty());
}
