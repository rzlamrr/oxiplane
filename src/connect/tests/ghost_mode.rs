//! Ghost mode: what the driver holds back, and "read after reply".
use super::chat_window::{ALICE, Harness, message_json};
use crate::ids::MessageId;
use crate::oxi::prefs::isolate_for_tests;
use crate::oxi::{OxiPrefs, set_prefs};

fn ghost() -> OxiPrefs {
    OxiPrefs {
        ghost: true,
        ..OxiPrefs::default()
    }
}

/// Alice's chat open with one page, under `prefs`.
fn open_chat(prefs: OxiPrefs) -> Harness {
    isolate_for_tests();
    set_prefs(prefs);
    let mut h = Harness::two_chats();
    let page = h.driver.select_chat(ALICE).unwrap().unwrap();
    h.answer(ALICE, page, &[58, 59, 60]);
    h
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

    set_prefs(OxiPrefs::default());
    h.driver.maybe_view_open_messages().unwrap();
    assert_eq!(h.sent("viewMessages", ALICE).len(), 1, "still due");
}

#[test]
fn ghost_mode_sends_no_typing_status() {
    let mut h = open_chat(ghost());
    h.driver.sync_outgoing_typing("hello", false, 0).unwrap();
    assert!(h.sent("sendChatAction", ALICE).is_empty());

    set_prefs(OxiPrefs {
        hide_typing: false,
        ..ghost()
    });
    h.driver.sync_outgoing_typing("hello", false, 0).unwrap();
    assert_eq!(h.sent("sendChatAction", ALICE).len(), 1);
}

#[test]
fn ghost_mode_watches_stories_unseen() {
    let mut h = open_chat(ghost());
    assert_eq!(h.driver.open_story(ALICE, 5), Ok(None));
    assert_eq!(h.driver.close_story(ALICE, 5), Ok(None));
    assert!(h.recorder.snapshot().iter().all(|j| !j.contains("Story\"")));

    set_prefs(OxiPrefs {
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
