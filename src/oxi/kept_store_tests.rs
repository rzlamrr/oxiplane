use super::*;
use crate::ids::FileId;
use crate::oxi::prefs::isolate_for_tests;
use crate::oxi::{OxiPrefs, set_shared_prefs};
use crate::telegram::envelope::DocumentContent;

fn message(id: i64, content: MessageContent) -> HistoryMessage {
    let mut row = Row {
        chat: ChatId(7),
        id: MessageId(id),
        date: 1_700_000_000,
        deleted: 1_700_000_100,
        text: String::new(),
        entities: Vec::new(),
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
    parse(lines(&keeping(rows)).as_bytes()).kept
}

fn keeping(rows: Vec<HistoryMessage>) -> OxiState {
    isolate_for_tests();
    set_shared_prefs(OxiPrefs::default());
    let mut session = crate::state::Session::new(
        crate::ids::AccountKey::primary(),
        std::sync::Arc::new(crate::diagnostics::MemorySink::new()),
    );
    session.restore_saved(Saved {
        kept: rows,
        edits: vec![(
            (7, 1),
            vec![EditVersion {
                text: "first".into(),
                date: 5,
            }],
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
    let saved = parse(lines(&keeping(rows)).as_bytes());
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

#[test]
fn a_line_this_version_cannot_read_costs_only_itself() {
    let good = lines(&keeping(vec![message(1, text("kept"))]));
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
    file.write(&keeping(vec![message(1, text("a secret plan"))]));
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
