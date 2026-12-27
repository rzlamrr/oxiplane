//! Deleting everything the user wrote in a group, a page at a time, and
//! going to a chat's first message.
use super::chat_window::{ALICE, Harness};
use crate::ids::{ChatId, MessageId, RequestId};
use serde_json::Value;

const GROUP: ChatId = ChatId(-30);
const ME: i64 = 500;

fn harness() -> Harness {
    let mut h = Harness::two_chats();
    h.ingest(&format!(
        r#"{{"@type":"updateOption","name":"my_id","value":{{"@type":"optionValueInteger","value":"{ME}"}}}}"#
    ));
    h.ingest(&format!(
        r#"{{"@type":"updateNewChat","chat":{{"id":{},"title":"Hikers","type":{{"@type":"chatTypeBasicGroup","basic_group_id":30}},"unread_count":0}}}}"#,
        GROUP.0
    ));
    h
}

fn mine(id: i64, content: &str) -> String {
    format!(
        r#"{{"@type":"message","id":{id},"chat_id":{},"is_outgoing":true,"date":1700000000,"sender_id":{{"@type":"messageSenderUser","user_id":{ME}}},"content":{content}}}"#,
        GROUP.0
    )
}

fn text(id: i64) -> String {
    mine(
        id,
        r#"{"@type":"messageText","text":{"@type":"formattedText","text":"m","entities":[]}}"#,
    )
}

fn found(h: &mut Harness, extra: &Value, messages: &[String], next: i64) {
    h.ingest(&format!(
        r#"{{"@type":"foundChatMessages","@extra":{extra},"total_count":9,"messages":[{}],"next_from_message_id":{next}}}"#,
        messages.join(",")
    ));
}

fn last(h: &Harness, kind: &str) -> Value {
    h.sent(kind, GROUP).last().cloned().expect("a request")
}

fn ok(h: &mut Harness, extra: &Value) {
    h.ingest(&format!(r#"{{"@type":"ok","@extra":{extra}}}"#));
}

fn refuse(h: &mut Harness, extra: &Value, code: i32) {
    h.ingest(&format!(
        r#"{{"@type":"error","@extra":{extra},"code":{code},"message":"no"}}"#
    ));
}

fn notes(h: &mut Harness) -> Vec<String> {
    h.driver.session.messages.message_action_note.take_all()
}

#[test]
fn every_page_is_searched_and_deleted_to_the_oldest_message() {
    let mut h = harness();
    h.driver.delete_own_messages(GROUP).unwrap();
    let search = last(&h, "searchChatMessages");
    assert_eq!(search["sender_id"]["user_id"], ME);
    assert_eq!(search["from_message_id"], 0);
    assert!(h.driver.session.deletes_own_messages(GROUP));
    assert!(!h.driver.delete_own_messages_tick(), "waits for the page");

    let joined = mine(8, r#"{"@type":"messageChatChangeTitle","title":"Hikers"}"#);
    found(&mut h, &search["@extra"], &[text(9), joined, text(7)], 7);
    assert!(h.driver.delete_own_messages_tick());
    let delete = last(&h, "deleteMessages");
    assert_eq!(delete["message_ids"], serde_json::json!([9, 7]));
    assert_eq!(delete["revoke"], true);

    ok(&mut h, &delete["@extra"]);
    assert!(h.driver.delete_own_messages_tick());
    let search = last(&h, "searchChatMessages");
    assert_eq!(search["from_message_id"], 7);
    found(&mut h, &search["@extra"], &[text(3)], 0);
    h.driver.delete_own_messages_tick();
    let delete = last(&h, "deleteMessages");
    ok(&mut h, &delete["@extra"]);

    assert!(!h.driver.session.deletes_own_messages(GROUP));
    assert_eq!(notes(&mut h), ["Your messages were deleted: 3."]);
}

#[test]
fn a_refused_message_does_not_keep_the_others() {
    let mut h = harness();
    h.driver.delete_own_messages(GROUP).unwrap();
    let search = last(&h, "searchChatMessages");
    found(&mut h, &search["@extra"], &[text(9), text(7)], 0);
    h.driver.delete_own_messages_tick();
    let both = last(&h, "deleteMessages");
    refuse(&mut h, &both["@extra"], 400);

    h.driver.delete_own_messages_tick();
    let first = last(&h, "deleteMessages");
    assert_eq!(first["message_ids"], serde_json::json!([9]));
    refuse(&mut h, &first["@extra"], 400);
    h.driver.delete_own_messages_tick();
    let second = last(&h, "deleteMessages");
    assert_eq!(second["message_ids"], serde_json::json!([7]));
    ok(&mut h, &second["@extra"]);

    assert!(!h.driver.session.deletes_own_messages(GROUP));
    let said = notes(&mut h);
    assert_eq!(said.len(), 1);
    assert!(said[0].contains("deleted: 1.") && said[0].contains("these: 1."));
}

#[test]
fn another_error_ends_it_and_says_so() {
    let mut h = harness();
    h.driver.delete_own_messages(GROUP).unwrap();
    let search = last(&h, "searchChatMessages");
    refuse(&mut h, &search["@extra"], 500);
    assert!(!h.driver.session.deletes_own_messages(GROUP));
    assert_eq!(notes(&mut h).len(), 1);
    assert!(!h.driver.delete_own_messages_tick());
}

#[test]
fn stopped_it_drops_the_page_on_its_way() {
    let mut h = harness();
    h.driver.delete_own_messages(GROUP).unwrap();
    let search = last(&h, "searchChatMessages");
    h.driver.session.stop_deleting_own_messages(GROUP);
    found(&mut h, &search["@extra"], &[text(9)], 0);
    assert!(!h.driver.delete_own_messages_tick());
    assert!(h.sent("deleteMessages", GROUP).is_empty());
    assert!(notes(&mut h).is_empty());
}

#[test]
fn only_groups_offer_it() {
    let mut h = harness();
    assert!(h.driver.session.can_delete_own_messages(GROUP));
    assert!(!h.driver.session.can_delete_own_messages(ALICE));
    assert!(h.driver.delete_own_messages(ALICE).is_err());
}

#[test]
fn the_first_message_is_loaded_and_landed_on() {
    let mut h = harness();
    let page = h.driver.select_chat(ALICE).unwrap().unwrap();
    let base = crate::state::FIRST_MESSAGE_ID.0;
    h.answer(ALICE, page, &[base * 58, base * 59, base * 60]);
    assert!(h.driver.session.can_jump_to_beginning(ALICE));

    let asked: RequestId = h.driver.jump_to_beginning().unwrap().expect("a page");
    let request = h.sent("getChatHistory", ALICE).last().cloned().unwrap();
    assert_eq!(request["from_message_id"], base);
    h.answer(ALICE, asked, &[base * 2, base * 3, base * 4]);
    assert_eq!(
        h.driver.session.search.chat_search.jump.message_id(),
        Some(MessageId(base * 2))
    );
}
