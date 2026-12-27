//! Ghost mode: what the driver holds back, and "read after reply".
use super::chat_window::{ALICE, Harness, message_json};
use crate::composer::ComposerSnapshot;
use crate::ids::{AccountKey, MessageId};
use crate::oxi::ghost;
use crate::oxi::prefs::isolate_for_tests;
use crate::oxi::sending::{self, SendingPrefs, WithoutSound};
use crate::oxi::{OxiPrefs, set_shared_prefs};

fn ghost() -> OxiPrefs {
    OxiPrefs {
        ghost: true,
        ..OxiPrefs::default()
    }
}

/// Alice's chat open with one page, under `prefs`.
fn open_chat(prefs: OxiPrefs) -> Harness {
    isolate_for_tests();
    ghost::isolate_for_tests();
    set_shared_prefs(prefs);
    open_alice()
}

fn open_alice() -> Harness {
    let mut h = Harness::two_chats();
    let page = h.driver.select_chat(ALICE).unwrap().unwrap();
    h.answer(ALICE, page, &[58, 59, 60]);
    h
}

/// Two accounts with choices of their own: this driver's, and one whose
/// ghost mode is the other way round.
fn separate(mine: OxiPrefs, others: OxiPrefs) -> Harness {
    isolate_for_tests();
    ghost::isolate_for_tests();
    set_shared_prefs(OxiPrefs::default());
    ghost::separate();
    ghost::set_prefs_of(&AccountKey::primary(), mine);
    ghost::set_prefs_of(&AccountKey("other".into()), others);
    let h = open_alice();
    assert_eq!(h.driver.session.account, AccountKey::primary());
    h
}

/// Everything ghost mode holds back, tried once in the chat just opened.
fn show_yourself(h: &mut Harness) -> Vec<String> {
    h.driver
        .view_messages(ALICE, &[MessageId(59), MessageId(60)])
        .unwrap();
    h.driver.sync_outgoing_typing("hello", false, 0).unwrap();
    h.driver.send_watching_animations(ALICE, "👍", 0).unwrap();
    h.driver.open_story(ALICE, 5).unwrap();
    h.driver.close_story(ALICE, 5).unwrap();
    let sent = h.recorder.snapshot();
    let mut kinds: Vec<String> = sent
        .iter()
        .filter_map(|json| serde_json::from_str::<serde_json::Value>(json).ok())
        .filter_map(|json| json["@type"].as_str().map(str::to_owned))
        .filter(|kind| {
            ["viewMessages", "sendChatAction", "openStory", "closeStory"].contains(&kind.as_str())
        })
        .collect();
    kinds.sort();
    kinds
}

#[test]
fn an_accounts_own_ghost_mode_hides_only_that_account() {
    let mut hidden = separate(ghost(), OxiPrefs::default());
    assert!(show_yourself(&mut hidden).is_empty());
    let mut seen = separate(OxiPrefs::default(), ghost());
    assert_eq!(
        show_yourself(&mut seen),
        [
            "closeStory",
            "openStory",
            "sendChatAction",
            "sendChatAction",
            "viewMessages"
        ]
    );
}

#[test]
fn only_the_ghosts_own_messages_wait_and_read_the_chat() {
    let options = |h: &mut Harness| {
        sending::isolate_for_tests();
        sending::set(SendingPrefs {
            without_sound: WithoutSound::GhostMode,
            ..delaying()
        });
        send_hello(h)
    };
    let mut h = separate(ghost(), OxiPrefs::default());
    let mine = options(&mut h);
    assert_eq!(mine["disable_notification"], true);
    assert!(!mine["scheduling_state"].is_null());
    sent_a_reply(&mut h);
    assert!(h.driver.read_replied_chats());

    let mut h = separate(OxiPrefs::default(), ghost());
    let mine = options(&mut h);
    assert_eq!(mine["disable_notification"], false);
    assert!(mine["scheduling_state"].is_null());
    sent_a_reply(&mut h);
    assert!(!h.driver.read_replied_chats(), "it was read as usual");
}

fn sent_a_reply(h: &mut Harness) {
    h.ingest(&format!(
        r#"{{"@type":"updateMessageSendSucceeded","message":{},"old_message_id":-1}}"#,
        message_json(ALICE.0, 61, true)
    ));
}

#[test]
fn ghost_mode_holds_read_receipts_back_until_it_is_off() {
    let mut h = open_chat(ghost());
    h.driver
        .view_messages(ALICE, &[MessageId(59), MessageId(60)])
        .unwrap();
    assert!(h.sent("viewMessages", ALICE).is_empty());

    set_shared_prefs(OxiPrefs::default());
    h.driver.maybe_view_open_messages().unwrap();
    assert_eq!(h.sent("viewMessages", ALICE).len(), 1, "still due");
}

#[test]
fn ghost_mode_sends_no_typing_status() {
    let mut h = open_chat(ghost());
    h.driver.sync_outgoing_typing("hello", false, 0).unwrap();
    assert!(h.sent("sendChatAction", ALICE).is_empty());

    set_shared_prefs(OxiPrefs {
        hide_typing: false,
        ..ghost()
    });
    h.driver.sync_outgoing_typing("hello", false, 0).unwrap();
    assert_eq!(h.sent("sendChatAction", ALICE).len(), 1);
}

#[test]
fn turning_ghost_mode_on_takes_the_typing_status_back() {
    let mut h = open_chat(OxiPrefs::default());
    h.driver.sync_outgoing_typing("hello", false, 0).unwrap();
    set_shared_prefs(ghost());
    h.driver.sync_outgoing_typing("hello", false, 1).unwrap();
    h.driver.sync_outgoing_typing("hello", false, 2).unwrap();
    let actions: Vec<_> = h
        .sent("sendChatAction", ALICE)
        .iter()
        .map(|sent| sent["action"]["@type"].clone())
        .collect();
    assert_eq!(actions, ["chatActionTyping", "chatActionCancel"]);
}

#[test]
fn ghost_mode_watches_stories_unseen() {
    let mut h = open_chat(ghost());
    assert_eq!(h.driver.open_story(ALICE, 5), Ok(None));
    assert_eq!(h.driver.close_story(ALICE, 5), Ok(None));
    assert!(h.recorder.snapshot().iter().all(|j| !j.contains("Story\"")));

    set_shared_prefs(OxiPrefs {
        hide_story_views: false,
        ..ghost()
    });
    assert!(h.driver.open_story(ALICE, 5).unwrap().is_some());
}

#[test]
fn a_reply_reads_the_chat() {
    let mut h = open_chat(ghost());
    assert!(h.sent("viewMessages", ALICE).is_empty());
    sent_a_reply(&mut h);
    assert!(h.driver.read_replied_chats());
    let viewed = h.sent("viewMessages", ALICE);
    assert_eq!(viewed.len(), 1);
    assert_eq!(viewed[0]["force_read"], true);
    assert!(!h.driver.read_replied_chats(), "once per reply");
}

#[test]
fn a_reply_reads_nothing_with_the_switch_off() {
    let mut h = open_chat(OxiPrefs {
        read_after_reply: false,
        ..ghost()
    });
    sent_a_reply(&mut h);
    assert!(!h.driver.read_replied_chats());
    assert!(h.sent("viewMessages", ALICE).is_empty());
}

#[test]
fn a_reply_waits_for_the_read_that_is_out() {
    let mut h = open_chat(ghost());
    sent_a_reply(&mut h);
    assert!(h.driver.read_replied_chats());
    let first = h.sent("viewMessages", ALICE)[0]["@extra"].clone();
    sent_a_reply(&mut h);
    assert!(!h.driver.read_replied_chats(), "one read at a time");
    h.ingest(&format!(r#"{{"@type":"ok","@extra":{first}}}"#));
    assert!(h.driver.read_replied_chats(), "and then the second reply's");
}

/// Telegram files every reply in a group under the thread it starts.
#[test]
fn only_a_reply_in_an_open_thread_leaves_the_chat_unread() {
    let reply = r#"{"@type":"updateMessageSendSucceeded","message":{"@type":"message","id":61,"chat_id":7,"is_outgoing":true,"date":1700000000,"topic_id":{"@type":"messageTopicThread","message_thread_id":58},"content":{"@type":"messageText","text":{"@type":"formattedText","text":"m61","entities":[]}}},"old_message_id":-1}"#;
    let mut h = open_chat(ghost());
    h.ingest(reply);
    assert!(h.driver.read_replied_chats(), "written in the chat itself");

    let mut h = open_chat(ghost());
    let request = h.driver.session.begin_thread(ALICE, MessageId(58));
    h.ingest(&format!(
        r#"{{"@type":"messageThreadInfo","@extra":"{}","chat_id":7,"message_thread_id":58,"reply_info":{{"@type":"messageReplyInfo","reply_count":1,"recent_replier_ids":[],"last_read_inbox_message_id":0,"last_read_outbox_message_id":0,"last_message_id":59}},"unread_message_count":0,"messages":[{}]}}"#,
        request.0,
        message_json(ALICE.0, 58, false)
    ));
    h.ingest(reply);
    assert!(!h.driver.read_replied_chats());
    assert!(h.sent("viewMessages", ALICE).is_empty());
}

fn viewed_ids(h: &Harness) -> Vec<serde_json::Value> {
    h.sent("viewMessages", ALICE)
        .iter()
        .map(|sent| sent["message_ids"].clone())
        .collect()
}

#[test]
fn read_up_to_here_reads_only_that_far() {
    let mut h = open_chat(ghost());
    let asked = h.driver.read_up_to_message(ALICE, MessageId(59));
    assert!(asked.is_ok_and(|asked| asked.is_some()));
    let viewed = h.sent("viewMessages", ALICE);
    assert_eq!(viewed.len(), 1);
    assert_eq!(viewed[0]["message_ids"], serde_json::json!([59]));
    assert_eq!(viewed[0]["force_read"], true);
    assert_eq!(
        viewed[0]["source"]["@type"], "messageSourceChatHistory",
        "read as the open chat"
    );
}

#[test]
fn your_own_message_has_nothing_to_read() {
    let mut h = open_chat(ghost());
    sent_a_reply(&mut h);
    assert_eq!(h.driver.read_up_to_message(ALICE, MessageId(61)), Ok(None));
    assert!(h.sent("viewMessages", ALICE).is_empty());
}

#[test]
fn a_reaction_reads_up_to_its_message() {
    let mut h = open_chat(ghost());
    h.driver
        .add_message_reaction(ALICE, MessageId(59), "👍")
        .unwrap();
    assert_eq!(viewed_ids(&h), [serde_json::json!([59])]);
    h.driver
        .remove_message_reaction(ALICE, MessageId(59), "👍")
        .unwrap();
    assert_eq!(viewed_ids(&h).len(), 1, "taking it back reads nothing");
}

#[test]
fn a_reaction_reads_nothing_with_the_switch_off() {
    let mut h = open_chat(OxiPrefs {
        read_after_reply: false,
        ..ghost()
    });
    h.driver
        .add_message_reaction(ALICE, MessageId(59), "👍")
        .unwrap();
    assert!(viewed_ids(&h).is_empty());
}

fn delaying() -> SendingPrefs {
    SendingPrefs {
        delay: true,
        ..SendingPrefs::OFF
    }
}

fn send_hello(h: &mut Harness) -> serde_json::Value {
    let snapshot = ComposerSnapshot::capture(ALICE, crate::ids::ViewGeneration(0), "hello");
    h.driver.send_snapshot(&snapshot).unwrap();
    h.sent("sendMessage", ALICE).pop().unwrap()["options"].clone()
}

#[test]
fn a_message_waits_by_the_servers_clock() {
    let mut h = open_chat(ghost());
    sending::isolate_for_tests();
    assert!(send_hello(&mut h)["scheduling_state"].is_null(), "off");

    sending::set(delaying());
    let ahead = crate::clock::unix_now_secs() + 5_000;
    h.ingest(&format!(
        r#"{{"@type":"updateOption","name":"unix_time","value":{{"@type":"optionValueInteger","value":"{ahead}"}}}}"#
    ));
    let date = send_hello(&mut h)["scheduling_state"]["send_date"]
        .as_i64()
        .unwrap();
    assert!((ahead + 12..ahead + 4_000).contains(&date));

    set_shared_prefs(OxiPrefs::default());
    assert!(
        send_hello(&mut h)["scheduling_state"].is_null(),
        "only in ghost mode"
    );
}

#[test]
fn a_delayed_message_reads_the_chat_once_it_is_out() {
    let mut h = open_chat(ghost());
    sending::isolate_for_tests();
    sending::set(delaying());
    h.ingest(&format!(
        r#"{{"@type":"updateNewMessage","message":{}}}"#,
        message_json(ALICE.0, 61, true)
    ));
    assert!(h.driver.read_replied_chats());
    assert_eq!(h.sent("viewMessages", ALICE).len(), 1);
}

#[test]
fn messages_go_without_sound_unless_the_chat_says_otherwise() {
    let mut h = open_chat(ghost());
    sending::isolate_for_tests();
    assert_eq!(send_hello(&mut h)["disable_notification"], false);
    sending::set(SendingPrefs {
        without_sound: WithoutSound::GhostMode,
        ..SendingPrefs::OFF
    });
    assert_eq!(send_hello(&mut h)["disable_notification"], true);
    let account = h.driver.session.account.clone();
    h.driver
        .session
        .sync
        .choose_silent(&account, ALICE.0, false);
    assert_eq!(send_hello(&mut h)["disable_notification"], false);
}
