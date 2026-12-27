//! One chat's "Show hidden" or "Hide Message" judges only that chat's
//! preview, and every preview still reads as if all were judged again.

use crate::diagnostics::{DiagnosticSink, MemorySink};
use crate::ids::{AccountKey, ChatId, MessageId};
use crate::oxi::filters::engine::isolate_for_tests;
use crate::oxi::filters::{Engine, RegexFilter, Rules};
use crate::state::Session;
use crate::telegram::client::copy_and_parse;
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

thread_local! {
    static EVALUATIONS: Cell<usize> = const { Cell::new(0) };
}

/// `Session::preview_hidden` judged one preview.
pub(super) fn count_evaluation() {
    EVALUATIONS.set(EVALUATIONS.get() + 1);
}

/// How many previews `run` judges.
fn evaluations(run: impl FnOnce()) -> usize {
    let before = EVALUATIONS.get();
    run();
    EVALUATIONS.get() - before
}

/// Supergroups are `GROUPS - n`; `EMPTY` has no last message.
const GROUPS: i64 = -1_000_000_000_000;
const ALBUM: i64 = GROUPS - 1;
const PLAIN: i64 = GROUPS - 2;
const OWN: i64 = GROUPS - 3;
const EMPTY: i64 = GROUPS - 4;
const FROM_BLOCKED: i64 = GROUPS - 5;
/// Sends to every group but `FROM_BLOCKED`.
const ANN: i64 = 6;
const BLOCKED: i64 = 7;

fn casino() -> Rules {
    Rules {
        enabled: true,
        enabled_in_chats: true,
        hide_from_blocked: true,
        filters: vec![RegexFilter::new("casino", None)],
        ..Rules::default()
    }
}

/// Chat, text, hidden.
type Preview = (i64, String, bool);
/// Chat, message, hidden.
type Row = (i64, i64, bool);

struct Chats {
    session: Session,
    seq: AtomicU64,
    sink: Arc<dyn DiagnosticSink>,
}

impl Chats {
    fn new() -> Self {
        isolate_for_tests();
        let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
        Self {
            session: Session::new(AccountKey::primary(), sink.clone()),
            seq: AtomicU64::new(0),
            sink,
        }
    }

    /// `count` groups whose last messages all match the filter.
    fn matching(count: i64) -> Self {
        let mut chats = Self::new();
        for n in 1..=count {
            chats.group(GROUPS - n);
            chats.last(GROUPS - n, &message(GROUPS - n, 1, ANN, "casino", ""));
        }
        chats.rules(casino());
        chats
    }

    fn apply(&mut self, json: &str) {
        let owned = copy_and_parse(json, &self.seq, &self.sink).unwrap();
        self.session.apply(owned);
    }

    fn rules(&mut self, rules: Rules) {
        self.session
            .set_message_filters(Arc::new(Engine::new(rules)));
    }

    fn group(&mut self, id: i64) {
        let supergroup = GROUPS - id;
        self.apply(&format!(
            r#"{{"@type":"updateNewChat","chat":{{"id":{id},"title":"C","type":{{"@type":"chatTypeSupergroup","supergroup_id":{supergroup},"is_channel":false}},"unread_count":0}}}}"#
        ));
    }

    fn last(&mut self, chat: i64, message: &str) {
        self.apply(&format!(
            r#"{{"@type":"updateChatLastMessage","chat_id":{chat},"last_message":{message},"positions":[]}}"#
        ));
    }

    /// The message arrives in the open chat and becomes its last one.
    fn arrives(&mut self, chat: i64, message: &str) {
        if self.session.open_chat_id() != Some(ChatId(chat)) {
            self.session.open_chat(ChatId(chat));
        }
        self.apply(&format!(
            r#"{{"@type":"updateNewMessage","message":{message}}}"#
        ));
        self.last(chat, message);
    }

    fn edit(&mut self, chat: i64, id: i64, text: &str) {
        self.apply(&format!(
            r#"{{"@type":"updateMessageContent","chat_id":{chat},"message_id":{id},"new_content":{}}}"#,
            content(text)
        ));
    }

    fn block(&mut self, user: i64, blocked: bool) {
        self.session.note_user_blocked(user, blocked);
    }

    fn show(&mut self, chat: i64, show: bool) {
        self.session.show_hidden_messages(ChatId(chat), show);
    }

    fn hide(&mut self, chat: i64, id: i64, hide: bool) {
        self.session
            .hide_messages(ChatId(chat), &[MessageId(id)], hide);
    }

    /// Each chat with its preview's text and whether it is hidden, then
    /// each loaded message with whether its row is.
    fn shown(&self) -> (Vec<Preview>, Vec<Row>) {
        let session = &self.session;
        let mut previews: Vec<_> = session
            .chats
            .iter()
            .map(|(id, chat)| (*id, chat.last_preview().to_string(), chat.last_hidden()))
            .collect();
        previews.sort();
        let mut rows: Vec<_> = session
            .histories
            .iter()
            .flat_map(|(chat, history)| {
                history.messages.iter().map(|(id, message)| {
                    let hidden = session.message_hidden(message, Some(&history.messages));
                    (*chat, *id, hidden)
                })
            })
            .collect();
        rows.sort_unstable();
        (previews, rows)
    }

    fn preview_hidden_in(&self, chat: i64) -> bool {
        self.session.chats[&chat].last_hidden()
    }
}

fn content(text: &str) -> String {
    format!(
        r#"{{"@type":"messageText","text":{{"@type":"formattedText","text":"{text}","entities":[]}}}}"#
    )
}

fn message(chat: i64, id: i64, sender: i64, text: &str, extra: &str) -> String {
    let content = content(text);
    format!(
        r#"{{"@type":"message","id":{id},"chat_id":{chat},"sender_id":{{"@type":"messageSenderUser","user_id":{sender}}},"is_outgoing":false,"date":{id},{extra}"content":{content}}}"#
    )
}

/// An album whose first item matches, a plain message, an own one, a chat
/// with none and one from a person who can be blocked.
fn mixed() -> Chats {
    let mut chats = Chats::new();
    for id in [ALBUM, PLAIN, OWN, EMPTY, FROM_BLOCKED] {
        chats.group(id);
    }
    chats.rules(casino());
    let album = r#""media_album_id":"77","#;
    chats.arrives(ALBUM, &message(ALBUM, 1, ANN, "casino", album));
    chats.arrives(ALBUM, &message(ALBUM, 2, ANN, "photo", album));
    chats.arrives(PLAIN, &message(PLAIN, 1, ANN, "best casino", ""));
    let own = message(OWN, 1, ANN, "casino", "")
        .replace(r#""is_outgoing":false"#, r#""is_outgoing":true"#);
    chats.arrives(OWN, &own);
    chats.arrives(FROM_BLOCKED, &message(FROM_BLOCKED, 1, BLOCKED, "hi", ""));
    chats
}

type Step = (&'static str, fn(&mut Chats));

const STEPS: &[Step] = &[
    ("show an album", |c| c.show(ALBUM, true)),
    ("show another chat", |c| c.show(PLAIN, true)),
    ("hide the album again", |c| c.show(ALBUM, false)),
    ("hide by hand ends showing", |c| c.hide(PLAIN, 1, true)),
    ("edit away the match", |c| c.edit(PLAIN, 1, "hello")),
    ("undo hiding by hand", |c| c.hide(PLAIN, 1, false)),
    ("edit in a match", |c| c.edit(PLAIN, 1, "casino night")),
    ("hide an own message by hand", |c| c.hide(OWN, 1, true)),
    ("show own messages", |c| c.show(OWN, true)),
    ("show a chat with no preview", |c| c.show(EMPTY, true)),
    ("hide in a chat with no preview", |c| c.hide(EMPTY, 9, true)),
    ("a chat not known", |c| c.show(GROUPS - 99, true)),
    ("block a sender", |c| c.block(BLOCKED, true)),
    ("show the blocked sender", |c| c.show(FROM_BLOCKED, true)),
    ("hide them again", |c| c.show(FROM_BLOCKED, false)),
    ("unblock", |c| c.block(BLOCKED, false)),
    ("hide one album item by hand", |c| c.hide(ALBUM, 2, true)),
    ("other rules", |c| {
        c.rules(Rules {
            filters: vec![RegexFilter::new("hi|photo", None)],
            ..casino()
        });
    }),
    ("undo the album item", |c| c.hide(ALBUM, 2, false)),
    ("a new last message", |c| {
        c.arrives(EMPTY, &message(EMPTY, 9, ANN, "hello", ""));
    }),
    ("filters off", |c| c.rules(Rules::default())),
    ("hide by hand with filters off", |c| c.hide(ALBUM, 2, true)),
    ("show with filters off", |c| c.show(ALBUM, true)),
    ("filters on again", |c| c.rules(casino())),
];

#[test]
fn each_change_reads_as_a_full_refresh() {
    let mut chats = mixed();
    let mut reference = mixed();
    assert!(chats.preview_hidden_in(ALBUM), "hidden with its album");
    assert!(!chats.preview_hidden_in(OWN));
    for (name, step) in STEPS {
        step(&mut chats);
        step(&mut reference);
        reference.session.refresh_filtered_previews(|_| true);
        assert_eq!(chats.shown(), reference.shown(), "{name}");
    }
}

#[test]
fn one_chats_change_judges_one_preview_however_many_there_are() {
    for count in [100, 1_000, 10_000] {
        let mut chats = Chats::matching(count);
        let one = GROUPS - count / 2;
        assert_eq!(evaluations(|| chats.show(one, true)), 1, "{count} chats");
        assert!(!chats.preview_hidden_in(one));
        assert!(chats.preview_hidden_in(one - 1), "others stay hidden");
        assert_eq!(evaluations(|| chats.show(one, false)), 1, "{count} chats");
        assert_eq!(evaluations(|| chats.hide(one, 1, true)), 1, "{count} chats");
        assert_eq!(evaluations(|| chats.hide(one, 1, false)), 1);
        assert!(chats.preview_hidden_in(one));

        let all = usize::try_from(count).unwrap();
        assert_eq!(evaluations(|| chats.rules(casino())), all, "rules");
        assert_eq!(
            evaluations(|| chats.block(BLOCKED, true)),
            0,
            "sent nothing"
        );
        chats.last(one, &message(one, 2, BLOCKED, "hi", ""));
        assert_eq!(evaluations(|| chats.block(BLOCKED, false)), 1);
        assert_eq!(evaluations(|| chats.block(ANN, true)), all - 1);
    }
}

#[test]
fn a_block_reaches_those_who_wrote_or_carried_the_message() {
    let forwarded = format!(
        r#""forward_info":{{"@type":"messageForwardInfo","date":1,"origin":{{"@type":"messageOriginUser","sender_user_id":{BLOCKED}}}}},"#
    );
    let carried = format!(r#""via_bot_user_id":{BLOCKED},"#);
    let mut chats = Chats::new();
    chats.rules(casino());
    for (id, extra) in [(ALBUM, &*forwarded), (OWN, &*carried), (PLAIN, "")] {
        chats.group(id);
        chats.last(id, &message(id, 1, ANN, "hi", extra));
    }
    let hidden = |chats: &Chats| [ALBUM, OWN, PLAIN].map(|id| chats.preview_hidden_in(id));
    assert_eq!(evaluations(|| chats.block(BLOCKED, true)), 2);
    assert_eq!(hidden(&chats), [true, true, false]);
    assert_eq!(evaluations(|| chats.block(BLOCKED, false)), 2);
    assert_eq!(hidden(&chats), [false; 3]);
    let page = || chats.session.note_blocked_page(&[BLOCKED, 8, 9]);
    assert_eq!(evaluations(page), 2, "a page of the block list");
    assert_eq!(hidden(&chats), [true, true, false]);
}

#[test]
fn a_chat_with_no_preview_still_tells_its_views() {
    let mut chats = mixed();
    for step in [
        (|c| c.show(EMPTY, true)) as fn(&mut Chats),
        |c| c.show(EMPTY, false),
        |c| c.hide(EMPTY, 9, true),
        |c| c.hide(EMPTY, 9, false),
    ] {
        let (session, filters) = (chats.session.revision, chats.session.filters.revision());
        assert_eq!(evaluations(|| step(&mut chats)), 0);
        assert_ne!(chats.session.revision, session);
        assert_ne!(chats.session.filters.revision(), filters);
    }
}

#[test]
fn an_album_is_judged_again_when_its_other_items_change() {
    let album = r#""media_album_id":"77","#;
    let mut chats = Chats::new();
    chats.group(ALBUM);
    chats.rules(casino());
    chats.last(ALBUM, &message(ALBUM, 2, ANN, "photo", album));
    assert!(!chats.preview_hidden_in(ALBUM), "alone it does not match");
    chats.session.open_chat(ChatId(ALBUM));
    let load = |chats: &mut Chats, id: i64, text: &str| {
        let json = message(ALBUM, id, ANN, text, album);
        chats.apply(&format!(
            r#"{{"@type":"updateNewMessage","message":{json}}}"#
        ));
    };
    load(&mut chats, 2, "photo");
    assert!(!chats.preview_hidden_in(ALBUM));
    load(&mut chats, 1, "casino");
    assert!(chats.preview_hidden_in(ALBUM), "another item loaded");
    chats.edit(ALBUM, 1, "hello");
    assert!(!chats.preview_hidden_in(ALBUM), "edited away");
    chats.edit(ALBUM, 1, "casino");
    assert!(chats.preview_hidden_in(ALBUM), "edited in");
    chats.apply(&format!(
        r#"{{"@type":"updateDeleteMessages","chat_id":{ALBUM},"message_ids":[1],"is_permanent":true,"from_cache":false}}"#
    ));
    assert!(!chats.preview_hidden_in(ALBUM), "deleted");
    // Each arrival is judged once for its notification.
    let arrival = |id: i64, extra: &str| {
        let json = message(ALBUM, id, ANN, "x", extra);
        format!(r#"{{"@type":"updateNewMessage","message":{json}}}"#)
    };
    for (json, judged) in [
        (arrival(3, album), 2),
        (arrival(4, r#""media_album_id":"78","#), 1),
        (arrival(5, ""), 1),
    ] {
        assert_eq!(evaluations(|| chats.apply(&json)), judged, "{json}");
    }
}
