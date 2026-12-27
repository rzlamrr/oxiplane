use super::*;
use crate::ids::FileId;
use crate::oxi::prefs::isolate_for_tests;
use crate::oxi::{OxiPrefs, set_shared_prefs};
use crate::telegram::envelope::DocumentContent;

const GOLDEN: &str = concat!(
    r#"{"Edited":{"chat":7,"id":1,"versions":[{"text":"first","date":5}]}}"#,
    "\n",
    r#"{"Deleted":{"chat":7,"id":2,"date":1700000000,"deleted":1700000100,"#,
    r#""text":"say \"hi\"\n😀","entities":[{"utf8_start":0,"utf8_end":3,"kind":"Bold"}],"#,
    r#""sender":{"User":{"user_id":7}},"outgoing":false,"edited":0,"via_bot":0,"#,
    r#""signature":"Ada","topic":{"Forum":3},"#,
    r#""forward":{"origin":{"HiddenUser":{"sender_name":"Grace"}},"date":9,"source":null,"psa_type":""},"#,
    r#""reply":{"Message":{"chat":7,"message":44,"quote":"quoted","quote_entities":[],"#,
    r#""preview":"the whole","origin":null,"origin_date":0}}}}"#,
    "\n",
    r#"{"Deleted":{"chat":7,"id":5,"date":1700000000,"deleted":1700000100,"#,
    r#""text":"b","sender":{"User":{"user_id":7}},"outgoing":false,"edited":0,"via_bot":0}}"#,
);

fn message(id: i64, content: MessageContent) -> HistoryMessage {
    let mut row = Row {
        chat: ChatId(7),
        id: MessageId(id),
        date: 1_700_000_000,
        deleted: 1_700_000_100,
        text: "".into(),
        entities: Vec::new().into(),
        sender: Some(MessageSender::User { user_id: 7 }),
        outgoing: false,
        edited: 0,
        via_bot: 0,
        signature: None,
        topic: None,
        forward: None,
        reply: None,
    }
    .restored();
    row.content = content;
    row
}

fn text(text: &str) -> MessageContent {
    MessageContent::Text(TextContent::plain(text))
}

/// Through the file's lines and back.
fn round_trip(rows: Vec<HistoryMessage>) -> Vec<HistoryMessage> {
    let saved = parse(&lines(&keeping(rows)));
    saved.kept.iter().map(|row| (**row).clone()).collect()
}

fn keeping(rows: Vec<HistoryMessage>) -> Snapshot {
    state_with(rows).snapshot()
}

fn state_with(rows: Vec<HistoryMessage>) -> OxiState {
    isolate_for_tests();
    set_shared_prefs(OxiPrefs::default());
    let mut session = crate::state::Session::new(
        crate::ids::AccountKey::primary(),
        std::sync::Arc::new(crate::diagnostics::MemorySink::new()),
    );
    session.restore_saved(Saved {
        kept: rows.into_iter().map(Into::into).collect(),
        edits: vec![(
            (7, 1),
            vec![EditVersion {
                text: "first".into(),
                date: 5,
            }]
            .into(),
        )],
    });
    std::mem::take(&mut session.oxi)
}

#[test]
fn a_text_comes_back_as_it_was() {
    let mut row = message(1, text("hello there"));
    if let MessageContent::Text(text) = &mut row.content {
        text.entities = vec![TextEntity {
            utf8_start: 6,
            utf8_end: 11,
            kind: TextEntityKind::Bold,
        }];
    }
    row.author_signature = Some("Ada".into());
    row.extras.topic = Some(MessageTopic::Forum(3));
    row.extras.edit_date = 1_700_000_050;
    row.forward_info = Some(MessageForwardInfo {
        origin: MessageOrigin::HiddenUser {
            sender_name: "Grace".into(),
        },
        date: 9,
        source: None,
        psa_type: String::new(),
    });
    row.reply_to = Some(MessageReplyTo::Message(ReplyToMessage {
        chat_id: ChatId(7),
        message_id: MessageId(44),
        quote_text: Some("quoted".into()),
        quote_entities: vec![TextEntity {
            utf8_start: 0,
            utf8_end: 6,
            kind: TextEntityKind::Italic,
        }],
        content_preview: None,
        origin: None,
        origin_send_date: 0,
        content: None,
    }));
    assert_eq!(round_trip(vec![row.clone()]), vec![row]);
}

#[test]
fn the_order_and_the_earlier_texts_come_back() {
    let rows = vec![message(5, text("b")), message(2, text("a"))];
    let saved = parse(&lines(&keeping(rows)));
    let ids: Vec<i64> = saved.kept.iter().map(|row| row.id.0).collect();
    assert_eq!(ids, vec![5, 2], "oldest first, as they were deleted");
    assert_eq!(saved.edits.len(), 1);
    assert_eq!(saved.edits[0].0, (7, 1));
    assert_eq!(saved.edits[0].1[0].text, "first");
}

fn shown(content: MessageContent) -> (String, Vec<TextEntity>) {
    let rows = round_trip(vec![message(1, content)]);
    match &rows[0].content {
        MessageContent::Text(text) => (text.text.clone(), text.entities.clone()),
        other => panic!("{other:?}"),
    }
}

/// TDLib knows neither the message nor its file any more.
#[test]
fn media_comes_back_as_what_it_was_and_its_caption() {
    let (text, entities) = shown(MessageContent::Document(DocumentContent {
        file_name: "naïve.pdf".into(),
        caption: "read this".into(),
        caption_entities: vec![TextEntity {
            utf8_start: 0,
            utf8_end: 4,
            kind: TextEntityKind::Bold,
        }],
        mime_type: String::new(),
        file_id: FileId(4),
        thumbnail: None,
        minithumbnail: None,
        size: 0,
    }));
    assert_eq!(text, "naïve.pdf\nread this");
    let covered: Vec<&str> = entities
        .iter()
        .filter_map(|entity| text.get(entity.utf8_start..entity.utf8_end))
        .collect();
    assert_eq!(covered, vec!["naïve.pdf", "read"]);
}

/// Files of earlier versions hold exactly these bytes.
#[test]
fn the_lines_are_written_as_they_always_were() {
    let mut full = message(2, text("say \"hi\"\n\u{1F600}"));
    if let MessageContent::Text(text) = &mut full.content {
        text.entities = vec![TextEntity {
            utf8_start: 0,
            utf8_end: 3,
            kind: TextEntityKind::Bold,
        }];
    }
    full.author_signature = Some("Ada".into());
    full.extras.topic = Some(MessageTopic::Forum(3));
    full.forward_info = Some(MessageForwardInfo {
        origin: MessageOrigin::HiddenUser {
            sender_name: "Grace".into(),
        },
        date: 9,
        source: None,
        psa_type: String::new(),
    });
    full.reply_to = Some(MessageReplyTo::Message(ReplyToMessage {
        chat_id: ChatId(7),
        message_id: MessageId(44),
        quote_text: Some("quoted".into()),
        quote_entities: Vec::new(),
        content_preview: None,
        origin: None,
        origin_send_date: 0,
        content: Some(Box::new(text("the whole"))),
    }));
    let state = keeping(vec![full, message(5, text("b"))]);
    let written = lines(&state);
    assert_eq!(String::from_utf8(written).unwrap(), GOLDEN);
}

/// The newest copies stay when not all fit, and a line that is one byte too
/// long ends the file: nothing older is squeezed in.
#[test]
fn past_the_size_limit_the_oldest_are_left_out() {
    let line = |id, chars: usize| message(id, text(&"x".repeat(chars)));
    let empty = lines(&keeping(vec![line(3, 0)])).len() - lines(&keeping(vec![])).len() - 1;
    let ids = |newest: usize| {
        let saved = parse(&lines(&keeping(vec![
            line(1, 0),
            line(2, SAVED_MAX / 2),
            line(3, newest),
        ])));
        assert!(saved.edits.is_empty(), "earlier texts come after them");
        saved.kept.iter().map(|row| row.id.0).collect::<Vec<_>>()
    };
    let rest = SAVED_MAX - SAVED_MAX / 2 - 2 * empty;
    assert_eq!(ids(rest), [2, 3], "to the byte");
    assert_eq!(ids(rest + 1), [3]);
}

#[test]
fn a_line_this_version_cannot_read_costs_only_itself() {
    let good = String::from_utf8(lines(&keeping(vec![message(1, text("kept"))]))).unwrap();
    let saved = parse(format!("{{\"Later\":1}}\n{good}\nnot json").as_bytes());
    assert_eq!(saved.kept.len(), 1);
    assert_eq!(saved.edits.len(), 1);
}

#[test]
fn an_entity_outside_its_text_is_left_out() {
    let outside = TextEntity {
        utf8_start: 1,
        utf8_end: 40,
        kind: TextEntityKind::Bold,
    };
    assert!(covered("short", vec![outside]).is_empty());
}

/// The words are on disk only sealed, and only this account's key opens
/// them.
#[test]
fn the_file_is_sealed_with_the_accounts_key() {
    let dir = std::env::temp_dir().join(format!("oxi-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let paths = AccountPaths::for_root(&dir, &crate::ids::AccountKey::primary());
    let key = |byte| DatabaseKey::from_bytes(vec![byte; 32]).unwrap();
    let file = KeptFile::new(&paths, &key(1));
    file.write(&state_with(vec![message(1, text("a secret plan"))]));
    crate::settings::flush_deferred_writes();

    let sealed = std::fs::read(paths.root.join(FILE)).unwrap();
    assert!(!sealed.windows(6).any(|part| part == b"secret"));
    assert_eq!(file.read().unwrap().kept.len(), 1);
    assert!(
        KeptFile::new(&paths, &key(2))
            .read()
            .unwrap()
            .kept
            .is_empty()
    );

    forget_all(&dir);
    assert!(!paths.root.join(FILE).exists());
    let _ = std::fs::remove_dir_all(&dir);
}
