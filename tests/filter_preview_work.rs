//! What a change to one chat's hidden messages allocates while the chat
//! list holds many long previews: the same however many chats there are.
//! `--nocapture` prints the counts.
#![allow(
    clippy::unwrap_used,
    reason = "integration test code is exempt (docs/contributing/panic-safety.md)"
)]

use oxi::diagnostics::{DiagnosticSink, MemorySink};
use oxi::ids::{AccountKey, ChatId, MessageId};
use oxi::oxi::filters::{Engine, RegexFilter, Rules};
use oxi::state::Session;
use oxi::telegram::client::copy_and_parse;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

/// Allocations and bytes asked for.
type Work = (usize, usize);

thread_local! {
    static WORK: Cell<Work> = const { Cell::new((0, 0)) };
}

struct Counting;

fn count(bytes: usize) {
    // Not counted while the thread is being torn down.
    let _ = WORK.try_with(|work| {
        let (calls, total) = work.get();
        work.set((calls + 1, total + bytes));
    });
}

// SAFETY: every call goes to `System` with the caller's own arguments;
// counting touches only a const-initialized `Cell`, which never allocates.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        // SAFETY: the caller upholds `alloc`'s contract.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `System` with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(new_size);
        // SAFETY: `ptr` came from `System` with this layout.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn work(run: impl FnOnce()) -> Work {
    let before = WORK.get();
    run();
    let after = WORK.get();
    (after.0 - before.0, after.1 - before.1)
}

const GROUPS: i64 = -1_000_000_000_000;
const PREVIEW_CHARS: usize = 2_000;

/// `count` groups, each with a long last message that matches no filter.
fn session(count: i64) -> Session {
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let seq = AtomicU64::new(0);
    let mut session = Session::new(AccountKey::primary(), sink.clone());
    let text = "x".repeat(PREVIEW_CHARS);
    for n in 1..=count {
        let id = GROUPS - n;
        for json in [
            format!(
                r#"{{"@type":"updateNewChat","chat":{{"id":{id},"title":"C","type":{{"@type":"chatTypeSupergroup","supergroup_id":{n},"is_channel":false}},"unread_count":0}}}}"#
            ),
            format!(
                r#"{{"@type":"updateChatLastMessage","chat_id":{id},"last_message":{{"@type":"message","id":1,"chat_id":{id},"sender_id":{{"@type":"messageSenderUser","user_id":6}},"is_outgoing":false,"date":1,"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"{text}","entities":[]}}}}}},"positions":[]}}"#
            ),
        ] {
            session.apply(copy_and_parse(&json, &seq, &sink).unwrap());
        }
    }
    session.set_message_filters(Arc::new(Engine::new(Rules {
        enabled: true,
        enabled_in_chats: true,
        filters: vec![RegexFilter::new("casino", None)],
        ..Rules::default()
    })));
    // The first change of each kind makes room in its set.
    let chat = ChatId(GROUPS - 1);
    session.show_hidden_messages(chat, true);
    session.hide_messages(chat, &[MessageId(1)], true);
    session.hide_messages(chat, &[MessageId(1)], false);
    session
}

#[test]
fn one_chats_change_copies_no_other_preview() {
    let measured: Vec<[Work; 3]> = [100, 1_000, 10_000]
        .into_iter()
        .map(|count| {
            let mut session = session(count);
            let chat = ChatId(GROUPS - 1);
            let counts = [
                work(|| session.show_hidden_messages(chat, true)),
                work(|| session.show_hidden_messages(chat, false)),
                work(|| session.hide_messages(chat, &[MessageId(1)], true)),
            ];
            println!("{count} chats, (allocations, bytes) to show, hide, hide one: {counts:?}");
            counts
        })
        .collect();
    assert!(
        measured.windows(2).all(|pair| pair[0] == pair[1]),
        "the work grows with the chat list"
    );
    for (_, bytes) in measured.into_iter().flatten() {
        // Matching builds the chat's own text once, in a string that grows
        // as it is filled.
        assert!(bytes < 4 * PREVIEW_CHARS, "{bytes} bytes");
    }
}
