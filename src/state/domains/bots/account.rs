//! The account on screen when it is a bot (signed in with a bot token).
//!
//! TDLib lists no chats and serves no history to a bot (`loadChats`,
//! `getChatHistory`: 400 "The method is not available to bots"). It does
//! send `updateNewMessage` and answers `getMessages`, so Oxiplane remembers
//! which messages it saw in which chat, per account and across restarts,
//! and builds the chat list and the history from them.
use crate::ids::{ChatId, MessageId, RequestId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::Path;

/// Where the remembered chats live, in the account's folder.
const BOT_CHATS_FILE: &str = "bot_chats.json";

/// Chats kept; the ones quiet for longest go first.
const MAX_CHATS: usize = 500;

/// Messages kept per chat; the oldest go first.
const MAX_MESSAGES: usize = 200;

/// Most ids one `getMessages` asks for (the server's own limit).
const MAX_PAGE: usize = 100;

/// Newest messages asked for to find a chat's last one: the first may be
/// deleted by now.
const TOP_MESSAGES: usize = 3;

/// A burst of messages is written once, this long after its first.
const SAVE_DELAY_MS: u64 = 5_000;

/// TDLib's ids of messages the server knows are multiples of this; the ones
/// between are local (a send on its way) and mean nothing after a restart.
const SERVER_ID: i64 = 1 << 20;

/// What is remembered of one chat.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeenChat {
    /// When its newest message was sent, in unix seconds.
    date: i32,
    incoming: BTreeSet<i64>,
    outgoing: BTreeSet<i64>,
    /// The newest message that was on screen. The server keeps no read
    /// position for a bot.
    read_till: i64,
}

impl SeenChat {
    fn newest(&self) -> Option<i64> {
        self.incoming.last().max(self.outgoing.last()).copied()
    }

    fn unread(&self) -> usize {
        self.incoming
            .iter()
            .rev()
            .take_while(|id| **id > self.read_till)
            .count()
    }

    fn remember(&mut self, id: i64, is_outgoing: bool, date: i32) {
        let side = if is_outgoing {
            &mut self.outgoing
        } else {
            &mut self.incoming
        };
        side.insert(id);
        self.date = self.date.max(date);
        while self.incoming.len() + self.outgoing.len() > MAX_MESSAGES {
            let oldest_is_incoming = match (self.incoming.first(), self.outgoing.first()) {
                (Some(incoming), Some(outgoing)) => incoming < outgoing,
                (incoming, _) => incoming.is_some(),
            };
            if oldest_is_incoming {
                self.incoming.pop_first();
            } else {
                self.outgoing.pop_first();
            }
        }
    }

    fn forget(&mut self, id: i64) -> bool {
        self.incoming.remove(&id) | self.outgoing.remove(&id)
    }

    /// The remembered ids, newest first.
    fn newest_first(&self) -> Vec<i64> {
        let mut ids: Vec<i64> = self.incoming.union(&self.outgoing).copied().collect();
        ids.reverse();
        ids
    }
}

/// The file: whose chats these are, and the chats.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BotChats {
    user_id: i64,
    chats: HashMap<i64, SeenChat>,
}

/// Whether the file is behind what is remembered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Save {
    Written,
    /// Changed since the last write; the driver's tick writes at `at_ms`.
    Due {
        at_ms: u64,
    },
}

// Pacing, to stay clear of Telegram's flood limits: a screen asks for
// older messages again as soon as an answer lands.
/// Least time between two older pages of a chat.
const PAGE_PAUSE_MS: u64 = 1_000;
/// Empty windows walked before the longer rest.
const SCAN_ROUNDS: u8 = 10;
const SCAN_REST_MS: u64 = 30_000;

/// Where a chat's walk down the message ids stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scan {
    /// An older page went out as `request`, asking down to `floor`.
    Asked {
        request: RequestId,
        floor: i64,
        rounds: u8,
    },
    /// It held nothing of the chat: the next one starts below `floor`.
    Empty { floor: i64, rounds: u8 },
}

/// A bot's remembered chats while its account runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotSeen {
    file: BotChats,
    save: Save,
    /// Chats whose last message is not known, newest first.
    top_wanted: VecDeque<ChatId>,
    /// The ids each history page asked for, by its request: the ones the
    /// answer leaves out are deleted.
    asked: HashMap<RequestId, Vec<i64>>,
    scans: HashMap<ChatId, Scan>,
    /// When each chat's next older page may go out.
    not_before: HashMap<ChatId, u64>,
    /// The chat whose older page was held back and is still wanted.
    scan_next: Option<ChatId>,
}

impl BotSeen {
    /// `user_id` turned out to be a bot nothing is remembered of. Due at
    /// once: the file is how the next start knows it is one, before TDLib
    /// says so.
    fn new(user_id: i64) -> Self {
        Self {
            file: BotChats {
                user_id,
                chats: HashMap::new(),
            },
            save: Save::Due { at_ms: 0 },
            top_wanted: VecDeque::new(),
            asked: HashMap::new(),
            scans: HashMap::new(),
            not_before: HashMap::new(),
            scan_next: None,
        }
    }

    fn restored(file: BotChats) -> Self {
        let mut chats: Vec<(i32, i64)> = file
            .chats
            .iter()
            .map(|(id, chat)| (chat.date, *id))
            .collect();
        chats.sort_unstable_by(|a, b| b.cmp(a));
        Self {
            file,
            save: Save::Written,
            top_wanted: chats.into_iter().map(|(_, id)| ChatId(id)).collect(),
            asked: HashMap::new(),
            scans: HashMap::new(),
            not_before: HashMap::new(),
            scan_next: None,
        }
    }

    /// The number an older page from `from` starts at, past the windows
    /// that held nothing.
    pub(crate) fn scan_from(&self, chat_id: ChatId, from: MessageId) -> MessageId {
        match self.scans.get(&chat_id) {
            Some(Scan::Empty { floor, .. }) => {
                let below = (floor - 1).max(1) * SERVER_ID;
                MessageId(if from.0 == 0 {
                    below
                } else {
                    from.0.min(below)
                })
            }
            _ => from,
        }
    }

    /// An older page went out asking for `ids`.
    pub(crate) fn scan_asked(
        &mut self,
        chat_id: ChatId,
        request: RequestId,
        ids: &[i64],
        now_ms: u64,
    ) {
        let Some(floor) = ids.iter().min().map(|id| id / SERVER_ID) else {
            return;
        };
        let rounds = match self.scans.get(&chat_id) {
            Some(Scan::Empty { rounds, .. }) => *rounds,
            _ => 0,
        };
        self.scans.insert(
            chat_id,
            Scan::Asked {
                request,
                floor,
                rounds,
            },
        );
        self.not_before
            .insert(chat_id, now_ms.saturating_add(PAGE_PAUSE_MS));
    }

    /// The older page held nothing older. True while there are lower ids
    /// left, so the chat's history has not been read to its start.
    pub(crate) fn scan_empty(&mut self, chat_id: ChatId, request: RequestId, now_ms: u64) -> bool {
        let (floor, rounds) = match self.scans.get(&chat_id) {
            Some(&Scan::Asked {
                request: asked,
                floor,
                rounds,
            }) if asked == request => (floor, rounds),
            _ => return false,
        };
        if floor <= 1 {
            self.scans.remove(&chat_id);
            return false;
        }
        let mut rounds = rounds + 1;
        if rounds >= SCAN_ROUNDS {
            rounds = 0;
            self.not_before
                .insert(chat_id, now_ms.saturating_add(SCAN_REST_MS));
        }
        self.scan_next = Some(chat_id);
        self.scans.insert(chat_id, Scan::Empty { floor, rounds });
        true
    }

    /// The older page held something.
    pub(crate) fn scan_done(&mut self, chat_id: ChatId) {
        self.scans.remove(&chat_id);
    }

    /// Whether the chat's next older page is too early; a held one is
    /// remembered and asked for when its time comes.
    pub(crate) fn scan_waits(&mut self, chat_id: ChatId, now_ms: u64) -> bool {
        let waits = self.not_before.get(&chat_id).is_some_and(|at| now_ms < *at);
        if waits {
            self.scan_next = Some(chat_id);
        }
        waits
    }

    /// The held page whose time came.
    pub(crate) fn take_scan_due(&mut self, now_ms: u64) -> Option<ChatId> {
        let chat_id = self.scan_next?;
        if self.not_before.get(&chat_id).is_some_and(|at| now_ms < *at) {
            return None;
        }
        self.scan_next.take()
    }

    fn changed(&mut self, now_ms: u64) {
        if self.save == Save::Written {
            self.save = Save::Due {
                at_ms: now_ms.saturating_add(SAVE_DELAY_MS),
            };
        }
    }

    pub(crate) fn remember(
        &mut self,
        chat_id: ChatId,
        id: MessageId,
        is_outgoing: bool,
        date: i32,
        now_ms: u64,
    ) {
        if id.0 <= 0 || id.0 % SERVER_ID != 0 {
            return;
        }
        self.file
            .chats
            .entry(chat_id.0)
            // What came before the bot was there is not unread.
            .or_insert_with(|| SeenChat {
                read_till: id.0 - SERVER_ID,
                ..SeenChat::default()
            })
            .remember(id.0, is_outgoing, date);
        if self.file.chats.len() > MAX_CHATS
            && let Some(quietest) = self
                .file
                .chats
                .iter()
                .filter(|(id, _)| **id != chat_id.0)
                .min_by_key(|(id, chat)| (chat.date, **id))
                .map(|(id, _)| *id)
        {
            self.file.chats.remove(&quietest);
        }
        self.changed(now_ms);
    }

    /// Messages that are gone. Whether the chat's newest one was among them.
    pub(crate) fn forget(&mut self, chat_id: ChatId, ids: &[i64], now_ms: u64) -> bool {
        let Some(chat) = self.file.chats.get_mut(&chat_id.0) else {
            return false;
        };
        let newest = chat.newest();
        let mut gone = false;
        for id in ids {
            gone |= chat.forget(*id);
        }
        let newest_gone = chat.newest() != newest;
        if gone {
            self.changed(now_ms);
        }
        newest_gone
    }

    /// Everything up to `id` was on screen. Whether that is news.
    pub(crate) fn read(&mut self, chat_id: ChatId, id: MessageId, now_ms: u64) -> bool {
        let Some(chat) = self
            .file
            .chats
            .get_mut(&chat_id.0)
            .filter(|chat| chat.read_till < id.0)
        else {
            return false;
        };
        chat.read_till = id.0;
        self.changed(now_ms);
        true
    }

    /// The unread count of a chat and the message it is read up to.
    pub(crate) fn read_state(&self, chat_id: ChatId) -> Option<(i32, MessageId)> {
        let chat = self.file.chats.get(&chat_id.0)?;
        let unread = i32::try_from(chat.unread()).unwrap_or(i32::MAX);
        Some((unread, MessageId(chat.read_till)))
    }

    pub(crate) fn date(&self, chat_id: ChatId) -> Option<i32> {
        self.file.chats.get(&chat_id.0).map(|chat| chat.date)
    }

    /// The ids `getChatHistory(from, offset, limit)` would page over, newest
    /// first: `offset` is negative for messages newer than `from`, and a
    /// `from` of 0 is the newest message.
    ///
    /// A supergroup or channel numbers its messages one by one and lets a
    /// bot read them all, so there the page counts down from the newest
    /// known id. Private chats and basic groups share one numbering over
    /// all chats of the bot: only remembered ids are known to be theirs.
    pub(crate) fn page(
        &self,
        chat_id: ChatId,
        own_numbering: bool,
        from: MessageId,
        offset: i32,
        limit: i32,
    ) -> Vec<i64> {
        let Some(chat) = self.file.chats.get(&chat_id.0) else {
            return Vec::new();
        };
        let limit = usize::try_from(limit).unwrap_or(0).min(MAX_PAGE);
        let newer = usize::try_from(offset.saturating_neg()).unwrap_or(0);
        if own_numbering {
            let Some(top) = chat.newest().map(|id| id / SERVER_ID) else {
                return Vec::new();
            };
            let start = match from.0 / SERVER_ID {
                _ if from.0 == 0 => top,
                number => {
                    let newer = i64::try_from(newer).unwrap_or(0);
                    number.saturating_add(newer).min(top)
                }
            };
            return (1..=start)
                .rev()
                .take(limit)
                .map(|number| number * SERVER_ID)
                .collect();
        }
        let ids = chat.newest_first();
        let at = match from.0 {
            0 => 0,
            from => ids.partition_point(|id| *id > from),
        };
        ids.into_iter()
            .skip(at.saturating_sub(newer))
            .take(limit)
            .collect()
    }

    /// A page of `ids` goes out as `request`; `out` says which requests
    /// still wait, so one that never got an answer leaves nothing here.
    pub(crate) fn page_asked(
        &mut self,
        request: RequestId,
        ids: Vec<i64>,
        out: impl Fn(RequestId) -> bool,
    ) {
        self.asked.retain(|request, _| out(*request));
        self.asked.insert(request, ids);
    }

    /// The ids `request` asked for, once.
    pub(crate) fn take_asked(&mut self, request: RequestId) -> Vec<i64> {
        self.asked.remove(&request).unwrap_or_default()
    }

    /// The chat's last message is not known (any more).
    pub(crate) fn want_top(&mut self, chat_id: ChatId) {
        if !self.top_wanted.contains(&chat_id) {
            self.top_wanted.push_front(chat_id);
        }
    }

    /// The next chat to ask the last message of, and the ids to ask for.
    pub(crate) fn next_top(&mut self) -> Option<(ChatId, Vec<i64>)> {
        while let Some(chat_id) = self.top_wanted.pop_front() {
            let ids = self.page(chat_id, false, MessageId(0), 0, i32::MAX);
            let ids: Vec<i64> = ids.into_iter().take(TOP_MESSAGES).collect();
            if !ids.is_empty() {
                return Some((chat_id, ids));
            }
        }
        None
    }

    /// The file's new content when a write is due at `now_ms`; the caller
    /// writes it. `u64::MAX` takes any change (the account closes).
    pub(crate) fn take_due(&mut self, now_ms: u64) -> Option<&BotChats> {
        match self.save {
            Save::Due { at_ms } if at_ms <= now_ms => {
                self.save = Save::Written;
                Some(&self.file)
            }
            _ => None,
        }
    }
}

/// Whose account this is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum BotAccount {
    /// A person's, or nothing said yet that it is a bot's.
    #[default]
    Person,
    /// The bot's whose chats these are. They count only while the account
    /// is signed in as that bot (`Session::bot_seen`).
    Bot(Box<BotSeen>),
}

impl BotAccount {
    /// A new client's account, from the chats [`load_bot_chats`] read.
    pub(crate) fn restored(chats: Option<BotChats>) -> Self {
        chats.map_or(Self::Person, |chats| {
            Self::Bot(Box::new(BotSeen::restored(chats)))
        })
    }

    pub(crate) fn bot(user_id: i64) -> Self {
        Self::Bot(Box::new(BotSeen::new(user_id)))
    }

    pub(crate) fn seen(&self, me: Option<i64>) -> Option<&BotSeen> {
        match self {
            Self::Bot(seen) if me == Some(seen.file.user_id) => Some(seen),
            _ => None,
        }
    }

    pub(crate) fn seen_mut(&mut self, me: Option<i64>) -> Option<&mut BotSeen> {
        match self {
            Self::Bot(seen) if me == Some(seen.file.user_id) => Some(seen),
            _ => None,
        }
    }
}

/// The chats remembered in the account folder `root`, if a bot was signed
/// in there. A file that cannot be read counts as none.
pub(crate) fn load_bot_chats(root: &Path) -> Option<BotChats> {
    crate::settings::read_with_pending(&root.join(BOT_CHATS_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<BotChats>(&bytes).ok())
        .filter(|chats| chats.user_id != 0)
}

pub(crate) fn save_bot_chats(root: &Path, chats: &BotChats) {
    crate::settings::write_json_deferred(&root.join(BOT_CHATS_FILE), chats);
}

/// Drop what is remembered in `root`. Written through the deferred queue
/// like the saves, so none of them lands after it.
pub(crate) fn forget_bot_chats(root: &Path) {
    if has_bot_chats(root) {
        save_bot_chats(root, &BotChats::default());
    }
}

pub(crate) fn has_bot_chats(root: &Path) -> bool {
    load_bot_chats(root).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAT: ChatId = ChatId(7);

    fn id(number: i64) -> MessageId {
        MessageId(number * SERVER_ID)
    }

    fn ids(numbers: &[i64]) -> Vec<i64> {
        numbers.iter().map(|number| number * SERVER_ID).collect()
    }

    fn seen(numbers: &[i64]) -> BotSeen {
        let mut seen = BotSeen::new(1);
        for number in numbers {
            seen.remember(CHAT, id(*number), number % 2 == 0, 100, 0);
        }
        seen
    }

    #[test]
    fn a_private_page_holds_only_remembered_ids() {
        let seen = seen(&[3, 4, 9, 12, 20]);
        let page = |from: i64, offset, limit| seen.page(CHAT, false, id(from), offset, limit);
        assert_eq!(page(0, 0, 2), ids(&[20, 12]));
        assert_eq!(page(12, 0, 50), ids(&[12, 9, 4, 3]));
        assert_eq!(page(9, -1, 3), ids(&[12, 9, 4]));
        assert_eq!(page(1, -2, 50), ids(&[4, 3]));
        assert!(
            seen.page(ChatId(8), false, id(0), 0, 50).is_empty(),
            "nothing is known of another chat"
        );
    }

    #[test]
    fn a_channel_page_counts_down_from_the_newest_id() {
        let seen = seen(&[5]);
        let page = |from: i64, offset, limit| seen.page(CHAT, true, id(from), offset, limit);
        assert_eq!(page(0, 0, 3), ids(&[5, 4, 3]));
        assert_eq!(page(3, 0, 50), ids(&[3, 2, 1]));
        assert_eq!(page(3, -25, 2), ids(&[5, 4]), "never past the newest");
    }

    #[test]
    fn local_ids_are_not_remembered_and_the_caps_hold() {
        let mut seen = seen(&[1]);
        seen.remember(CHAT, MessageId(SERVER_ID + 1), true, 100, 0);
        assert_eq!(seen.page(CHAT, false, id(0), 0, 50), ids(&[1]));
        for number in 2..=300 {
            seen.remember(CHAT, id(number), number % 2 == 0, 100, 0);
        }
        let kept = seen.file.chats.get(&CHAT.0).unwrap().newest_first();
        assert_eq!(kept.len(), MAX_MESSAGES);
        assert_eq!(kept.first().copied(), Some(id(300).0));
        assert_eq!(kept.last().copied(), Some(id(101).0));
        for chat in 0..600 {
            seen.remember(ChatId(1000 + chat), id(1), false, 200, 0);
        }
        assert_eq!(seen.file.chats.len(), MAX_CHATS);
        assert!(!seen.file.chats.contains_key(&CHAT.0), "the quietest went");
    }

    #[test]
    fn unread_counts_incoming_messages_past_the_read_one() {
        let mut seen = seen(&[1, 2, 3, 5]);
        assert_eq!(seen.read_state(CHAT), Some((3, MessageId(0))));
        assert!(seen.read(CHAT, id(3), 0));
        assert_eq!(seen.read_state(CHAT), Some((1, id(3))));
        assert!(!seen.read(CHAT, id(2), 0), "reading never goes back");
        assert!(seen.forget(CHAT, &[id(5).0], 0), "the newest one went");
        assert_eq!(seen.read_state(CHAT), Some((0, id(3))));
    }

    #[test]
    fn a_burst_is_written_once_after_the_delay() {
        let mut seen = BotSeen::new(1);
        assert!(seen.take_due(0).is_some(), "a new bot is written at once");
        seen.remember(CHAT, id(1), false, 1, 1_000);
        seen.remember(CHAT, id(2), false, 1, 4_000);
        assert!(seen.take_due(5_999).is_none());
        assert!(seen.take_due(6_000).is_some());
        assert!(seen.take_due(u64::MAX).is_none(), "nothing changed since");
    }

    #[test]
    fn restored_chats_ask_for_their_last_message_newest_first() {
        let mut seen = BotSeen::new(1);
        seen.remember(ChatId(1), id(1), false, 10, 0);
        seen.remember(ChatId(2), id(2), false, 30, 0);
        seen.remember(ChatId(3), id(3), false, 20, 0);
        let mut restored = BotSeen::restored(seen.file);
        let order: Vec<i64> =
            std::iter::from_fn(|| restored.next_top().map(|(chat, _)| chat.0)).collect();
        assert_eq!(order, vec![2, 3, 1]);
    }
}
