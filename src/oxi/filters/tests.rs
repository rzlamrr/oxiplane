use super::backup::{ImportError, export, plan_import};
use super::*;
use crate::diagnostics::{DiagnosticSink, MemorySink};
use crate::ids::{AccountKey, ChatId, MessageId};
use crate::state::Session;
use crate::telegram::client::copy_and_parse;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

const GROUP: i64 = -1_000_000_000_050;
const CHANNEL: i64 = -1_000_000_000_060;

fn on(filters: Vec<RegexFilter>) -> Rules {
    Rules {
        enabled: true,
        enabled_in_chats: true,
        filters,
        ..Rules::default()
    }
}

fn hides(filter: RegexFilter, text: &str) -> bool {
    Engine::new(on(vec![filter])).hides_text(7, text)
}

#[test]
fn expressions_match_as_in_icu() {
    let ads = RegexFilter::new("(?=.*sale)(?=.*today)", None);
    assert!(hides(ads.clone(), "Today: a big SALE"));
    assert!(!hides(ads.clone(), "a big sale"));
    let case = RegexFilter {
        case_insensitive: false,
        ..RegexFilter::new("SALE", None)
    };
    assert!(!hides(case, "sale"));
    assert!(hides(RegexFilter::new("^second$", None), "first\nsecond"));
    assert!(hides(RegexFilter::new(r"(\w)\1\1", None), "wooow"));
    let reversed = RegexFilter {
        reversed: true,
        ..RegexFilter::new("news", None)
    };
    assert!(hides(reversed.clone(), "gossip"));
    assert!(!hides(reversed, "news"));
}

#[test]
fn a_broken_or_runaway_expression_hides_nothing() {
    assert!(check_pattern("(").is_err());
    assert!(!hides(RegexFilter::new("(", None), "("));
    let runaway = RegexFilter {
        reversed: true,
        ..RegexFilter::new(r"^(a|a)*(?=b)\1$", None)
    };
    assert!(!hides(runaway, &"a".repeat(60)), "gives up");
}

#[test]
fn a_chat_has_its_own_filters_and_leaves_shared_ones() {
    let shared = RegexFilter::new("spam", None);
    let own = RegexFilter::new("eggs", Some(7));
    let mut rules = on(vec![shared.clone(), own]);
    rules.set_excluded(8, shared.id, true);
    let engine = Engine::new(rules);
    assert!(engine.hides_text(7, "eggs"));
    assert!(!engine.hides_text(9, "eggs"));
    assert!(engine.hides_text(9, "spam"));
    assert!(!engine.hides_text(8, "spam"));
}

#[test]
fn ids_are_the_ones_backups_use() {
    assert_eq!(dialog_id(ChatId(7)), 7);
    assert_eq!(dialog_id(ChatId(-40)), -40);
    assert_eq!(dialog_id(ChatId(GROUP)), -50);
    assert_eq!(chat_ids_of(-50), vec![ChatId(GROUP), ChatId(-50)]);
    let id = FilterId::random();
    assert_eq!(FilterId::parse(&id.to_string()), Some(id));
    assert_eq!(id.to_string().len(), 36);
    assert_eq!(FilterId::parse("nonsense"), None);
}

/// A list as AyuGram writes it.
const BACKUP: &str = r#"{
    "version": 2,
    "filters": [
        {"id":"0f8fad5b-d9cb-469f-a165-70867728950e","text":"casino","enabled":true,
         "reversed":false,"caseInsensitive":true,"dialogId":null},
        {"id":"7c9e6679-7425-40de-944b-e07fc1f90ae7","text":"bet","enabled":true,
         "reversed":false,"caseInsensitive":false,"dialogId":-50},
        {"id":"broken","text":"x"}
    ],
    "exclusions": [{"dialogId":-60,"filterId":"0f8fad5b-d9cb-469f-a165-70867728950e"}],
    "removeFiltersById": null,
    "removeExclusions": null,
    "peers": {"-50":"somegroup"}
}"#;

#[test]
fn an_oxigram_list_imports_and_comes_back_the_same() {
    let mut rules = Rules::default();
    let plan = plan_import(&rules, BACKUP).expect("a list");
    assert_eq!(plan.added.len(), 2, "the broken entry is left out");
    assert_eq!(plan.excluded.len(), 1);
    plan.apply(&mut rules);
    assert_eq!(rules.chats(), vec![(-60, 0, 1), (-50, 1, 0)]);

    let copied = export(&rules, &Default::default());
    assert_eq!(plan_import(&rules, &copied), Err(ImportError::NothingNew));
    let mut other = Rules::default();
    plan_import(&other, &copied).unwrap().apply(&mut other);
    assert_eq!(other, rules);
}

#[test]
fn an_import_can_change_and_remove() {
    let mut rules = Rules::default();
    plan_import(&rules, BACKUP).unwrap().apply(&mut rules);
    let update = r#"{"version":2,
        "filters":[{"id":"7c9e6679-7425-40de-944b-e07fc1f90ae7","text":"wager","enabled":true}],
        "removeFiltersById":["0f8fad5b-d9cb-469f-a165-70867728950e"]}"#;
    let plan = plan_import(&rules, update).unwrap();
    assert_eq!((plan.changed.len(), plan.removed.len()), (1, 1));
    plan.apply(&mut rules);
    assert_eq!(rules.filters.len(), 1);
    assert_eq!(
        rules.filters.first().map(|f| f.text.as_str()),
        Some("wager")
    );
    assert!(rules.exclusions.is_empty(), "gone with its filter");
}

#[test]
fn what_is_not_a_list_says_so() {
    let rules = Rules::default();
    for text in ["", "hello", "[]", "{}"] {
        assert_eq!(plan_import(&rules, text), Err(ImportError::NotFilters));
    }
    let newer = r#"{"version":3,"filters":[]}"#;
    assert_eq!(plan_import(&rules, newer), Err(ImportError::TooNew));
}

#[test]
fn a_damaged_file_is_kept_aside() {
    let root = crate::scratch::process_dir("oxi-filter-rules");
    std::fs::create_dir_all(&root).unwrap();
    let paths = crate::settings::app_prefs_paths(&root);
    std::fs::create_dir_all(&paths.root).unwrap();
    let file = paths.root.join("oxi_filters.json");
    std::fs::write(&file, "{ not json").unwrap();
    assert_eq!(rules::load(&paths), Rules::default());
    let aside = file.with_extension("json.damaged");
    assert_eq!(std::fs::read_to_string(aside).unwrap(), "{ not json");
}

struct Chats {
    session: Session,
    seq: AtomicU64,
    sink: Arc<dyn DiagnosticSink>,
}

fn message(chat: i64, id: i64, sender: &str, text: &str, extra: &str) -> String {
    format!(
        r#"{{"@type":"message","id":{id},"chat_id":{chat},"sender_id":{sender},"is_outgoing":false,"date":{id},{extra}"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"{text}","entities":[]}}}}}}"#
    )
}

fn user(id: i64) -> String {
    format!(r#"{{"@type":"messageSenderUser","user_id":{id}}}"#)
}

impl Chats {
    /// A group, a channel and a private chat with user 5, under `rules`.
    fn new(rules: Rules) -> Self {
        engine::isolate_for_tests();
        let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
        let mut chats = Self {
            session: Session::new(AccountKey::primary(), sink.clone()),
            seq: AtomicU64::new(0),
            sink,
        };
        for (id, kind) in [
            (
                GROUP,
                r#"{"@type":"chatTypeSupergroup","supergroup_id":50,"is_channel":false}"#,
            ),
            (
                CHANNEL,
                r#"{"@type":"chatTypeSupergroup","supergroup_id":60,"is_channel":true}"#,
            ),
            (5, r#"{"@type":"chatTypePrivate","user_id":5}"#),
        ] {
            chats.apply(&format!(
                r#"{{"@type":"updateNewChat","chat":{{"id":{id},"title":"C{id}","type":{kind},"unread_count":0}}}}"#
            ));
        }
        chats.set(rules);
        chats
    }

    fn set(&mut self, rules: Rules) {
        self.session
            .set_message_filters(Arc::new(Engine::new(rules)));
    }

    fn apply(&mut self, json: &str) {
        let owned = copy_and_parse(json, &self.seq, &self.sink).unwrap();
        self.session.apply(owned);
    }

    fn block(&mut self, user: i64, blocked: bool) {
        let list = if blocked {
            r#"{"@type":"blockListMain"}"#
        } else {
            "null"
        };
        self.apply(&format!(
            r#"{{"@type":"updateChatBlockList","chat_id":{user},"block_list":{list}}}"#
        ));
    }

    /// The message arrives in the open chat and becomes its last one.
    fn arrives(&mut self, chat: i64, id: i64, sender: &str, text: &str, extra: &str) {
        if self.session.open_chat_id() != Some(ChatId(chat)) {
            self.session.open_chat(ChatId(chat));
        }
        let message = message(chat, id, sender, text, extra);
        self.apply(&format!(
            r#"{{"@type":"updateNewMessage","message":{message}}}"#
        ));
        self.apply(&format!(
            r#"{{"@type":"updateChatLastMessage","chat_id":{chat},"last_message":{message},"positions":[]}}"#
        ));
    }

    fn hidden(&self, chat: i64, id: i64) -> bool {
        let list = &self
            .session
            .histories
            .get(&chat)
            .expect("a history")
            .messages;
        let message = list.get(&id).expect("a loaded message");
        self.session.message_hidden(message, Some(list))
    }

    fn preview(&self, chat: i64) -> &str {
        self.session
            .chats
            .get(&chat)
            .expect("a chat")
            .last_preview()
    }
}

#[test]
fn a_match_hides_the_row_and_the_preview() {
    let mut chats = Chats::new(on(vec![RegexFilter::new("casino", None)]));
    chats.arrives(GROUP, 1, &user(6), "hello", "");
    assert!(!chats.hidden(GROUP, 1));
    assert_eq!(chats.preview(GROUP), "hello");
    chats.arrives(GROUP, 2, &user(6), "best casino", "");
    assert!(chats.hidden(GROUP, 2));
    assert_eq!(chats.preview(GROUP), "", "no text in the chat list");
    let chat = chats.session.chats.get(&GROUP).unwrap();
    assert_eq!(chat.sidebar_preview(), "");
    assert!(chat.last_message().is_some(), "its date and place stay");

    chats.session.show_hidden_messages(ChatId(GROUP), true);
    assert!(!chats.hidden(GROUP, 2));
    assert_eq!(chats.preview(GROUP), "best casino");
    chats.session.show_hidden_messages(ChatId(GROUP), false);
    assert_eq!(chats.preview(GROUP), "");

    chats.set(Rules::default());
    assert!(!chats.hidden(GROUP, 2), "filters off");
    assert_eq!(chats.preview(GROUP), "best casino");
}

#[test]
fn an_edit_is_judged_again() {
    let mut chats = Chats::new(on(vec![RegexFilter::new("casino", None)]));
    chats.arrives(GROUP, 1, &user(6), "hello", "");
    chats.apply(&format!(
        r#"{{"@type":"updateMessageContent","chat_id":{GROUP},"message_id":1,"new_content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"casino","entities":[]}}}}}}"#
    ));
    assert!(chats.hidden(GROUP, 1));
    assert_eq!(chats.preview(GROUP), "");
}

#[test]
fn own_messages_are_never_hidden() {
    let mut chats = Chats::new(on(vec![RegexFilter::new("casino", None)]));
    chats.session.open_chat(ChatId(GROUP));
    let own = message(GROUP, 1, &user(1), "casino", "")
        .replace(r#""is_outgoing":false"#, r#""is_outgoing":true"#);
    chats.apply(&format!(
        r#"{{"@type":"updateNewMessage","message":{own}}}"#
    ));
    assert!(!chats.hidden(GROUP, 1));
}

#[test]
fn outside_channels_expressions_need_their_switch() {
    let mut rules = on(vec![RegexFilter::new("casino", None)]);
    rules.enabled_in_chats = false;
    let mut chats = Chats::new(rules);
    let channel = format!(r#"{{"@type":"messageSenderChat","chat_id":{CHANNEL}}}"#);
    chats.arrives(CHANNEL, 1, &channel, "casino", "");
    assert!(chats.hidden(CHANNEL, 1));
    chats.arrives(GROUP, 1, &user(6), "casino", "");
    assert!(!chats.hidden(GROUP, 1));
}

#[test]
fn blocked_people_are_hidden_in_groups_only() {
    let rules = Rules {
        enabled: true,
        hide_from_blocked: true,
        ..Rules::default()
    };
    let mut chats = Chats::new(rules);
    chats.arrives(5, 1, &user(5), "hi", "");
    chats.arrives(GROUP, 1, &user(5), "hi all", "");
    assert!(!chats.hidden(GROUP, 1), "not blocked yet");
    chats.block(5, true);
    assert!(chats.hidden(GROUP, 1));
    assert_eq!(chats.preview(GROUP), "");
    assert!(!chats.hidden(5, 1), "their own chat stays");

    let forwarded = r#""forward_info":{"@type":"messageForwardInfo","origin":{"@type":"messageOriginUser","sender_user_id":5},"date":1},"#;
    chats.arrives(GROUP, 2, &user(6), "see this", forwarded);
    assert!(chats.hidden(GROUP, 2), "someone else forwards them");
    chats.block(5, false);
    assert!(!chats.hidden(GROUP, 1));
    assert_eq!(chats.preview(GROUP), "see this");
}

#[test]
fn a_hidden_sender_goes_without_being_blocked() {
    let mut chats = Chats::new(Rules {
        enabled: true,
        shadow_banned: vec![6],
        ..Rules::default()
    });
    chats.arrives(GROUP, 1, &user(6), "hi", "");
    chats.arrives(GROUP, 2, &user(8), "hi", "");
    assert!(chats.hidden(GROUP, 1));
    assert!(!chats.hidden(GROUP, 2));
    let typing = |id: i64| {
        format!(
            r#"{{"@type":"updateChatAction","chat_id":{GROUP},"sender_id":{},"action":{{"@type":"chatActionTyping"}}}}"#,
            user(id)
        )
    };
    chats.apply(&typing(6));
    let actions = |chats: &Chats| chats.session.chats[&GROUP].sender_actions.len();
    assert_eq!(actions(&chats), 0, "not seen typing");
    chats.apply(&typing(8));
    assert_eq!(actions(&chats), 1);
}

#[test]
fn a_hidden_message_does_not_notify() {
    let mut chats = Chats::new(on(vec![RegexFilter::new("casino", None)]));
    let arrives = |chats: &mut Chats, id: i64, text: &str| {
        let message = message(GROUP, id, &user(6), text, "");
        chats.apply(&format!(
            r#"{{"@type":"updateNewMessage","message":{message}}}"#
        ));
        chats.session.settings.pending_notifications.len()
    };
    assert_eq!(arrives(&mut chats, 1, "casino"), 0);
    assert_eq!(arrives(&mut chats, 2, "hello"), 1);
}

#[test]
fn an_album_hides_as_one() {
    let mut chats = Chats::new(on(vec![RegexFilter::new("casino", None)]));
    let album = r#""media_album_id":"77","#;
    chats.arrives(GROUP, 1, &user(6), "casino", album);
    chats.arrives(GROUP, 2, &user(6), "photo", album);
    chats.arrives(GROUP, 3, &user(6), "photo", "");
    assert!(chats.hidden(GROUP, 1));
    assert!(chats.hidden(GROUP, 2));
    assert!(!chats.hidden(GROUP, 3));
}

#[test]
fn a_reply_does_not_quote_a_hidden_message() {
    let mut chats = Chats::new(on(vec![RegexFilter::new("casino", None)]));
    chats.arrives(GROUP, 1, &user(6), "casino", "");
    let reply = format!(
        r#""reply_to":{{"@type":"messageReplyToMessage","chat_id":{GROUP},"message_id":1}},"#
    );
    chats.arrives(GROUP, 2, &user(8), "no thanks", &reply);
    let header = |chats: &Chats| {
        let message = chats
            .session
            .loaded_message(ChatId(GROUP), MessageId(2))
            .expect("loaded");
        chats.session.reply_header(message).is_some()
    };
    assert!(!header(&chats));
    chats.set(Rules::default());
    assert!(header(&chats));
}

#[test]
fn filters_see_links_buttons_and_the_type() {
    use crate::telegram::envelope::effective_content;
    let mut chats = Chats::new(Rules::default());
    let markup = r#""reply_markup":{"@type":"replyMarkupInlineKeyboard","rows":[[{"@type":"inlineKeyboardButton","text":"Join","type":{"@type":"inlineKeyboardButtonTypeUrl","url":"https://t.me/x"}}]]},"#;
    chats.arrives(GROUP, 1, &user(6), "Look", markup);
    let message = chats
        .session
        .loaded_message(ChatId(GROUP), MessageId(1))
        .unwrap();
    let text = FilterText::new(
        effective_content(&message.content, None),
        message.reply_markup.as_ref(),
        None,
    );
    let text = text.single();
    assert!(text.starts_with("Look"), "{text}");
    assert!(
        text.contains("<button>Join https://t.me/x</button>"),
        "{text}"
    );
    assert!(text.ends_with("<type>0</type>"), "{text}");
}

#[test]
fn an_edit_keeps_the_buttons_and_an_album_reads_as_one() {
    let mut chats = Chats::new(Rules::default());
    let markup = r#""reply_markup":{"@type":"replyMarkupInlineKeyboard","rows":[[{"@type":"inlineKeyboardButton","text":"Join","type":{"@type":"inlineKeyboardButtonTypeUrl","url":"https://t.me/x"}}]]},"#;
    chats.arrives(GROUP, 1, &user(6), "Look", markup);
    chats.arrives(GROUP, 2, &user(6), "Größer 🙂 und länger", "");
    chats.arrives(GROUP, 3, &user(6), "", "");
    let text = |id| {
        let message = chats.session.loaded_message(ChatId(GROUP), MessageId(id));
        let message = message.unwrap();
        FilterText::new(&message.content, message.reply_markup.as_ref(), None)
    };
    let (mut first, second, empty) = (text(1), text(2), text(3));
    let button = "<button>Join https://t.me/x</button>\n";
    assert_eq!(first.single(), format!("Look{button}\n<type>0</type>"));
    assert_eq!(empty.single(), "\n<type>0</type>");
    assert_eq!(
        FilterText::album(&[first.clone(), empty, second]),
        format!("Look\nGrößer 🙂 und länger\n{button}\n<type>0</type>")
    );
    let longer = chats.session.loaded_message(ChatId(GROUP), MessageId(2));
    first.edited(&longer.unwrap().content);
    assert_eq!(
        first.single(),
        format!("Größer 🙂 und länger{button}\n<type>0</type>")
    );
}

#[test]
fn messages_on_screen_are_matched_once_however_many_pass() {
    let engine = Engine::new(on(vec![RegexFilter::new("casino", None)]));
    let shown: Vec<String> = (0..50).map(|n| format!("casino {n}")).collect();
    for turn in 0..600 {
        assert!(shown.iter().all(|text| engine.hides_text(1, text)));
        for passing in 0..100 {
            assert!(!engine.hides_text(1, &format!("coffee {turn} {passing}")));
        }
    }
    assert_eq!(engine.matched(), 50 + 60_000);
}
