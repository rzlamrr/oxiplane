//! Repeat Message, and forwarding by sending again, through the driver.
use super::chat_window::{ALICE, BOB, Harness};
use crate::composer::ForwardDraft;
use crate::connect::RepeatAs;
use crate::ids::{MessageId, TopicId};
use crate::oxi::tools::{ToolPrefs, isolate_for_tests, set_prefs};
use serde_json::Value;
use std::path::PathBuf;

const TEXT: MessageId = MessageId(60);
const PHOTO: MessageId = MessageId(61);

/// Alice's chat open under `prefs`, with a text and a photo not downloaded.
fn open_chat(prefs: ToolPrefs) -> Harness {
    isolate_for_tests();
    set_prefs(prefs);
    let mut h = Harness::two_chats();
    let page = h.driver.select_chat(ALICE).unwrap().unwrap();
    h.answer(ALICE, page, &[59, 60]);
    h.ingest(&format!(
        r#"{{"@type":"updateNewMessage","message":{{"@type":"message","id":61,"chat_id":7,"is_outgoing":false,"date":1700000001,"content":{{"@type":"messagePhoto","photo":{{"@type":"photo","has_stickers":false,"sizes":[{{"@type":"photoSize","type":"x","photo":{},"width":80,"height":60,"progressive_sizes":[]}}]}},"caption":{{"@type":"formattedText","text":"look","entities":[]}},"show_caption_above_media":false,"has_spoiler":false,"is_secret":false}}}}}}"#,
        file_json("", false)
    ));
    h
}

fn protect(h: &mut Harness) {
    h.ingest(
        r#"{"@type":"updateChatHasProtectedContent","chat_id":7,"has_protected_content":true}"#,
    );
}

fn file_json(path: &str, done: bool) -> String {
    format!(
        r#"{{"@type":"file","id":500,"size":4,"expected_size":4,"local":{{"@type":"localFile","path":{},"can_be_downloaded":true,"can_be_deleted":true,"is_downloading_active":false,"is_downloading_completed":{done},"download_offset":0,"downloaded_prefix_size":0,"downloaded_size":0}},"remote":{{"@type":"remoteFile","id":"","unique_id":"","is_uploading_active":false,"is_uploading_completed":true,"uploaded_size":4}}}}"#,
        serde_json::to_string(path).unwrap()
    )
}

fn forward(h: &mut Harness, ids: &[MessageId]) {
    let mut draft = ForwardDraft::from_message(ALICE, TopicId::None, ids[0], false).unwrap();
    draft.message_ids = ids.to_vec();
    h.driver.forward_messages(BOB, &draft).unwrap();
}

/// The photo's file arrives, and the job runs to its end.
fn photo_arrives(h: &mut Harness) -> PathBuf {
    let dir = crate::scratch::unique_dir("quill-oxi-resend-test");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("photo.jpg");
    std::fs::write(&path, b"jpeg").unwrap();
    h.ingest(&format!(
        r#"{{"@type":"updateFile","file":{}}}"#,
        file_json(path.to_str().unwrap(), true)
    ));
    for _ in 0..500 {
        h.driver.resend_tick();
        if h.driver.session.messages.forwards.resends.is_empty() {
            return path;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the job never ended");
}

fn content(sent: &Value) -> &Value {
    &sent["input_message_content"]
}

#[test]
fn repeat_forwards_the_message_into_its_own_chat() {
    let mut h = open_chat(ToolPrefs::default());
    h.driver
        .repeat_messages(ALICE, &[TEXT], RepeatAs::Forward)
        .unwrap();
    let sent = h.sent("forwardMessages", ALICE);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["from_chat_id"], ALICE.0);
    assert_eq!(sent[0]["message_ids"][0], TEXT.0);
    assert_eq!(sent[0]["send_copy"], false);
}

#[test]
fn repeat_with_shift_sends_it_as_the_users_own() {
    let mut h = open_chat(ToolPrefs::default());
    h.driver
        .repeat_messages(ALICE, &[TEXT], RepeatAs::Copy)
        .unwrap();
    assert!(h.sent("forwardMessages", ALICE).is_empty());
    let sent = h.sent("sendMessage", ALICE);
    assert_eq!(sent.len(), 1);
    assert_eq!(content(&sent[0])["@type"], "inputMessageForwarded");
    assert_eq!(content(&sent[0])["copy_options"]["send_copy"], true);
}

#[test]
fn a_protected_text_goes_out_as_a_new_message() {
    let mut h = open_chat(ToolPrefs::default());
    protect(&mut h);
    forward(&mut h, &[TEXT]);
    assert!(h.sent("forwardMessages", BOB).is_empty());
    let sent = h.sent("sendMessage", BOB);
    assert_eq!(sent.len(), 1);
    assert_eq!(content(&sent[0])["text"]["text"], "m60");
    let done = h.driver.session.messages.forwards.take_result().unwrap();
    assert_eq!(done.forwarded_ids, [TEXT]);
    assert_eq!(done.requested, 1);
}

#[test]
fn a_protected_photo_is_downloaded_and_uploaded_as_a_new_file() {
    let mut h = open_chat(ToolPrefs::default());
    protect(&mut h);
    forward(&mut h, &[TEXT, PHOTO]);
    assert!(
        h.sent("sendMessage", BOB).is_empty(),
        "nothing goes out before the whole job is ready"
    );
    let asked = h.recorder.snapshot();
    assert!(asked.iter().any(|j| j.contains("\"downloadFile\"")));

    let original = photo_arrives(&mut h);
    let sent = h.sent("sendMessage", BOB);
    assert_eq!(sent.len(), 2, "in their order");
    assert_eq!(content(&sent[0])["@type"], "inputMessageText");
    let photo = content(&sent[1]);
    assert_eq!(photo["@type"], "inputMessagePhoto");
    assert_eq!(photo["caption"]["text"], "look");
    let upload = PathBuf::from(photo["photo"]["photo"]["path"].as_str().unwrap());
    assert_ne!(upload, original, "TDLib would reuse the file it knows");
    assert_eq!(std::fs::read(upload).unwrap(), b"jpeg");
}

#[test]
fn a_cancelled_copy_sends_nothing() {
    let mut h = open_chat(ToolPrefs::default());
    protect(&mut h);
    forward(&mut h, &[TEXT, PHOTO]);
    let id = h.driver.session.messages.forwards.resends.jobs()[0].id;
    h.driver.cancel_resend(id);
    assert!(h.driver.session.messages.forwards.resends.is_empty());
    photo_arrives(&mut h);
    assert!(h.sent("sendMessage", BOB).is_empty());
}

#[test]
fn an_open_chat_and_a_switched_off_tool_leave_it_to_telegram() {
    let mut h = open_chat(ToolPrefs::default());
    forward(&mut h, &[TEXT]);
    assert_eq!(h.sent("forwardMessages", BOB).len(), 1);

    let mut h = open_chat(ToolPrefs {
        copy_protected: false,
        ..ToolPrefs::default()
    });
    protect(&mut h);
    forward(&mut h, &[TEXT]);
    assert_eq!(h.sent("forwardMessages", BOB).len(), 1);
    assert!(h.sent("sendMessage", BOB).is_empty());
}
