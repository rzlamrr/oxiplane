//! Kept deleted messages across restarts: read once the account is known,
//! written a moment after a change and at close, gone with the account.
use super::super::*;
use super::chat_window::{ALICE, BOB, Harness};
use crate::clock::Instant;
use crate::ids::{ChatId, MessageId};
use crate::oxi::prefs::isolate_for_tests;
use crate::oxi::{OxiPrefs, set_shared_prefs};
use std::time::Duration;

/// A client signed in as user 1, with Alice's chat open and loaded.
fn signed_in(mut h: Harness, ids: &[i64]) -> Harness {
    isolate_for_tests();
    set_shared_prefs(OxiPrefs::default());
    h.ingest(r#"{"@type":"updateOption","name":"my_id","value":{"@type":"optionValueInteger","value":"1"}}"#);
    let page = h.driver.select_chat(ALICE).unwrap().unwrap();
    h.answer(ALICE, page, ids);
    h
}

/// The next start of the app over the same account folder.
fn restarted(h: &Harness, ids: &[i64]) -> Harness {
    crate::settings::flush_deferred_writes();
    let prepared = PreparedConnect {
        account: h.driver.session.account.clone(),
        paths: h.driver.paths.clone(),
        database_key: h.driver.database_key.clone(),
        database_exists: true,
    };
    signed_in(Harness::two_chats_in(h.dir.clone(), prepared), ids)
}

fn deleted(h: &mut Harness, chat: ChatId, ids: &[i64]) {
    h.ingest(&format!(
        r#"{{"@type":"updateDeleteMessages","chat_id":{},"message_ids":{ids:?},"is_permanent":true,"from_cache":false}}"#,
        chat.0
    ));
}

/// Ticks until the file is read and what changed is written.
fn settle(h: &mut Harness) {
    let start = Instant::now();
    for seconds in [0, 0, 1, 3, 4] {
        h.driver
            .kept_store_tick(start + Duration::from_secs(seconds));
    }
}

fn rows(h: &Harness) -> Vec<(i64, bool)> {
    h.history(ALICE)
        .messages
        .values()
        .map(|row| (row.id.0, row.is_deleted()))
        .collect()
}

fn file(h: &Harness) -> std::path::PathBuf {
    h.driver.paths.root.join("kept-messages.bin")
}

#[test]
fn a_deleted_message_is_back_in_its_place_after_a_restart() {
    let mut h = signed_in(Harness::two_chats(), &[58, 59, 60]);
    settle(&mut h);
    deleted(&mut h, ALICE, &[59]);
    settle(&mut h);

    let mut next = restarted(&h, &[58, 60]);
    assert_eq!(rows(&next), vec![(58, false), (60, false)]);
    settle(&mut next);
    assert_eq!(rows(&next), vec![(58, false), (59, true), (60, false)]);
}

#[test]
fn a_change_waits_for_the_ones_that_come_with_it() {
    let mut h = signed_in(Harness::two_chats(), &[58, 59, 60]);
    settle(&mut h);
    let start = Instant::now();
    deleted(&mut h, ALICE, &[59]);
    h.driver.kept_store_tick(start);
    h.driver.kept_store_tick(start + Duration::from_secs(1));
    crate::settings::flush_deferred_writes();
    assert!(!file(&h).exists(), "not yet");
    h.driver.kept_store_tick(start + Duration::from_secs(2));
    crate::settings::flush_deferred_writes();
    assert!(file(&h).exists());
}

#[test]
fn closing_writes_what_the_tick_had_not() {
    let mut h = signed_in(Harness::two_chats(), &[58, 59, 60]);
    settle(&mut h);
    deleted(&mut h, ALICE, &[59]);
    crate::connect::closing::begin_close(&mut h.driver);
    let mut next = restarted(&h, &[58, 60]);
    settle(&mut next);
    assert!(next.driver.session.oxi.is_kept(ALICE, MessageId(59)));
}

/// A message deleted before the file was read joins the ones in it.
#[test]
fn what_was_kept_before_the_file_was_read_is_saved_with_it() {
    let mut h = signed_in(Harness::two_chats(), &[58, 59, 60]);
    settle(&mut h);
    deleted(&mut h, ALICE, &[59]);
    settle(&mut h);

    let mut next = restarted(&h, &[58, 60]);
    deleted(&mut next, ALICE, &[58]);
    settle(&mut next);

    let mut last = restarted(&next, &[60]);
    settle(&mut last);
    assert_eq!(last.driver.session.oxi.kept_counts(), (2, 0));
}

#[test]
fn earlier_texts_come_back_too() {
    let mut h = signed_in(Harness::two_chats(), &[58, 59, 60]);
    settle(&mut h);
    h.ingest(r#"{"@type":"updateMessageContent","chat_id":7,"message_id":59,"new_content":{"@type":"messageText","text":{"@type":"formattedText","text":"changed","entities":[]}}}"#);
    settle(&mut h);
    let mut next = restarted(&h, &[58, 59, 60]);
    settle(&mut next);
    let versions = next.driver.session.oxi.versions(ALICE, MessageId(59));
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].text, "m59");
}

#[test]
fn removing_the_last_copy_leaves_no_file() {
    let mut h = signed_in(Harness::two_chats(), &[58, 59, 60]);
    settle(&mut h);
    deleted(&mut h, ALICE, &[59]);
    settle(&mut h);
    crate::settings::flush_deferred_writes();
    assert!(file(&h).exists());
    h.driver
        .session
        .forget_kept_messages(ALICE, &[MessageId(59)]);
    settle(&mut h);
    assert!(!file(&h).exists());
}

#[test]
fn deleting_every_copy_empties_the_chats_and_the_disk_at_once() {
    let mut h = signed_in(Harness::two_chats(), &[58, 59, 60]);
    settle(&mut h);
    h.ingest(&format!(
        r#"{{"@type":"updateNewMessage","message":{}}}"#,
        super::chat_window::message_json(BOB.0, 61, false)
    ));
    deleted(&mut h, ALICE, &[59]);
    deleted(&mut h, BOB, &[61]);
    settle(&mut h);
    assert_eq!(h.driver.session.oxi.kept_counts(), (2, 0));

    h.driver.forget_all_kept();
    crate::settings::flush_deferred_writes();
    assert_eq!(h.driver.session.oxi.kept_counts(), (0, 0));
    assert_eq!(rows(&h), vec![(58, false), (60, false)]);
    assert!(!file(&h).exists());
}

/// The save may still be on its way to the disk, or not have started.
#[test]
fn deleting_every_copy_during_a_save_leaves_no_file() {
    let mut h = signed_in(Harness::two_chats(), &[58, 59, 60]);
    settle(&mut h);
    let disk = crate::settings::hold_deferred_write(&file(&h));
    deleted(&mut h, ALICE, &[59]);
    settle(&mut h);
    let slow = std::thread::spawn(move || drop(disk));
    h.driver.forget_all_kept();
    slow.join().unwrap();
    crate::settings::flush_deferred_writes();
    assert!(!file(&h).exists());
    let mut next = restarted(&h, &[58, 60]);
    settle(&mut next);
    assert_eq!(next.driver.session.oxi.kept_counts(), (0, 0));
}

#[test]
fn with_saving_off_nothing_is_read_or_written() {
    let mut h = signed_in(Harness::two_chats(), &[58, 59, 60]);
    set_shared_prefs(OxiPrefs {
        save_kept: false,
        ..OxiPrefs::default()
    });
    deleted(&mut h, ALICE, &[59]);
    settle(&mut h);
    crate::connect::closing::begin_close(&mut h.driver);
    crate::settings::flush_deferred_writes();
    assert!(!file(&h).exists());
    assert!(h.driver.session.oxi.is_kept(ALICE, MessageId(59)));
}

/// Who signs in next in the same slot sees nothing of it.
#[test]
fn a_log_out_drops_the_copies_and_writes_no_file() {
    let mut h = signed_in(Harness::two_chats(), &[58, 59, 60]);
    settle(&mut h);
    deleted(&mut h, ALICE, &[59]);
    settle(&mut h);
    h.ingest(r#"{"@type":"updateAuthorizationState","authorization_state":{"@type":"authorizationStateLoggingOut"}}"#);
    crate::oxi::kept_store::forget(&h.driver.paths.root);
    settle(&mut h);
    crate::connect::closing::begin_close(&mut h.driver);
    crate::settings::flush_deferred_writes();
    assert_eq!(h.driver.session.oxi.kept_counts(), (0, 0));
    assert!(!file(&h).exists());
}

/// Another user signed in over the folder: what the last one kept is
/// dropped before it could be read.
#[test]
fn another_user_in_the_folder_gets_nothing() {
    let mut h = signed_in(Harness::two_chats(), &[58, 59, 60]);
    settle(&mut h);
    deleted(&mut h, ALICE, &[59]);
    settle(&mut h);
    crate::settings::flush_deferred_writes();
    std::fs::write(h.driver.paths.root.join("owner.json"), br#"{"user_id":2}"#).unwrap();
    let mut next = restarted(&h, &[58, 60]);
    settle(&mut next);
    assert_eq!(next.driver.session.oxi.kept_counts(), (0, 0));
}

#[test]
fn a_damaged_file_is_as_good_as_none() {
    let mut h = signed_in(Harness::two_chats(), &[58, 59, 60]);
    settle(&mut h);
    deleted(&mut h, ALICE, &[59]);
    settle(&mut h);
    crate::settings::flush_deferred_writes();
    std::fs::write(file(&h), b"OXK1 not a sealed file at all, only longer").unwrap();
    let mut next = restarted(&h, &[58, 60]);
    settle(&mut next);
    assert_eq!(next.driver.session.oxi.kept_counts(), (0, 0));
    deleted(&mut next, ALICE, &[58]);
    settle(&mut next);
    let mut last = restarted(&next, &[60]);
    settle(&mut last);
    assert!(last.driver.session.oxi.is_kept(ALICE, MessageId(58)));
}
