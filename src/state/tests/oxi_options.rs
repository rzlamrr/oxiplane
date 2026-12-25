//! Reducer tests: what Oxi's small options change in a session.
use super::common::*;
use super::*;
use crate::oxi::options::{PinGuard, SmallOptions};

const CHANNEL: &str = r#"{"@type":"updateNewChat","chat":{"id":13,"title":"Demo channel","type":{"@type":"chatTypeSupergroup","supergroup_id":13,"is_channel":true},"unread_count":0}}"#;
const PROMOTED: &str = r#"{"@type":"updateChatPosition","chat_id":13,"position":{"@type":"chatPosition","list":{"@type":"chatListMain"},"order":"10","is_pinned":false,"source":{"@type":"chatSourceMtprotoProxy"}}}"#;
const LISTED: &str = r#"{"@type":"updateChatPosition","chat_id":13,"position":{"@type":"chatPosition","list":{"@type":"chatListMain"},"order":"10","is_pinned":false}}"#;
const STORIES: &str = r#"{"@type":"updateChatActiveStories","active_stories":{"@type":"chatActiveStories","chat_id":13,"list":{"@type":"storyListMain"},"order":5,"max_read_story_id":0,"stories":[{"@type":"storyInfo","story_id":1,"date":100,"is_for_close_friends":false}]}}"#;

fn with(change: impl FnOnce(&mut SmallOptions)) -> PinGuard {
    let mut options = SmallOptions::OFF;
    change(&mut options);
    options.pin()
}

fn session_after(updates: &[&str]) -> Session {
    let (mut session, sink) = session();
    let seq = AtomicU64::new(0);
    for update in updates {
        apply_json(&mut session, &seq, &sink, update);
    }
    session
}

#[test]
fn hiding_ads_leaves_out_promoted_chats_only() {
    let promoted = session_after(&[CHANNEL, PROMOTED]);
    let joined = session_after(&[CHANNEL, LISTED]);
    assert_eq!(promoted.ordered_chats().len(), 1);
    assert!(!promoted.sponsored_hidden());
    let _hide = with(|options| options.disable_ads = true);
    assert!(promoted.ordered_chats().is_empty());
    assert_eq!(joined.ordered_chats().len(), 1);
    assert!(promoted.sponsored_hidden(), "without Premium too");
}

#[test]
fn hiding_stories_takes_the_ring_off_the_photo() {
    let session = session_after(&[CHANNEL, STORIES]);
    assert!(session.chat_story_ring(13).is_some());
    let _hide = with(|options| options.disable_stories = true);
    assert!(session.chat_story_ring(13).is_none());
}

#[test]
fn the_similar_channels_strip_can_start_folded() {
    let _fold = with(|options| options.collapse_similar_channels = true);
    let mut session = session_after(&[CHANNEL]);
    let sink = Arc::new(MemorySink::new());
    let extra = session.request(RequestPurpose::JoinChat, Some(ChatId(13)));
    apply_json(
        &mut session,
        &AtomicU64::new(9),
        &sink,
        &format!(
            r#"{{"@type":"chatJoinResultSuccess","@extra":"{}","chat_id":13}}"#,
            extra.0
        ),
    );
    assert!(!session.similar_strip(ChatId(13)).expect("strip").expanded);
}

#[test]
fn local_premium_does_not_claim_a_subscription() {
    let (mut session, _) = session();
    session.payments.premium_option = Some(false);
    assert!(!session.my_is_premium() && !session.is_premium());
    let _local = with(|options| options.local_premium = true);
    assert!(session.my_is_premium() && session.is_premium());
    assert!(
        !session.has_paid_premium(),
        "limits keep to the real status"
    );
}
