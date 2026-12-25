//! Oxi page entries.

use crate::lang::keys;
use crate::settings_catalog::{Entry, Page};

const P: Page = Page::Oxi;

pub(super) const ENTRIES: &[Entry] = &[
    Entry::new("oxi.ghost", P, keys::Q_OXI_GHOST)
        .section(keys::Q_OXI_SEC_GHOST)
        .keywords(&["invisible", "stealth", "incognito"]),
    Entry::new("oxi.hide_read", P, keys::Q_OXI_HIDE_READ)
        .section(keys::Q_OXI_SEC_GHOST)
        .keywords(&["unread", "seen", "ticks"]),
    Entry::new("oxi.hide_stories", P, keys::Q_OXI_HIDE_STORIES).section(keys::Q_OXI_SEC_GHOST),
    Entry::new("oxi.hide_online", P, keys::Q_OXI_HIDE_ONLINE)
        .section(keys::Q_OXI_SEC_GHOST)
        .keywords(&["offline", "presence"]),
    Entry::new("oxi.hide_typing", P, keys::Q_OXI_HIDE_TYPING).section(keys::Q_OXI_SEC_GHOST),
    Entry::new("oxi.read_after_reply", P, keys::Q_OXI_READ_AFTER_REPLY)
        .section(keys::Q_OXI_SEC_GHOST),
    Entry::new("oxi.keep_deleted", P, keys::Q_OXI_KEEP_DELETED)
        .section(keys::Q_OXI_SEC_KEPT)
        .keywords(&["anti-recall", "antirevoke", "unsend"]),
    Entry::new("oxi.keep_edits", P, keys::Q_OXI_KEEP_EDITS).section(keys::Q_OXI_SEC_KEPT),
    Entry::new("oxi.streamer", P, keys::Q_OXI_STREAMER)
        .section(keys::Q_OXI_SEC_STREAMER)
        .keywords(&["obs", "record", "screenshot"]),
    Entry::new("oxi.filters", P, keys::Q_OXI_FILTERS_ON)
        .section(keys::Q_OXI_SEC_FILTERS)
        .keywords(&["regex", "spam", "ads", "mute"]),
    Entry::new("oxi.filters_in_chats", P, keys::Q_OXI_FILTERS_IN_CHATS)
        .section(keys::Q_OXI_SEC_FILTERS),
    Entry::new("oxi.filters_blocked", P, keys::Q_OXI_FILTERS_BLOCKED)
        .section(keys::Q_OXI_SEC_FILTERS)
        .keywords(&["shadow ban", "ignore"]),
    Entry::new("oxi.filters_list", P, keys::Q_OXI_FILTERS_LIST)
        .section(keys::Q_OXI_SEC_FILTERS)
        .keywords(&["regular expression", "import", "export"]),
];
