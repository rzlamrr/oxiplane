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
    Entry::new("oxi.message_details", P, keys::Q_OXI_TOOLS_DETAILS)
        .section(keys::Q_OXI_TOOLS_SEC)
        .keywords(&["id", "info", "datacenter"]),
    Entry::new("oxi.message_repeat", P, keys::Q_OXI_TOOLS_REPEAT)
        .section(keys::Q_OXI_TOOLS_SEC)
        .keywords(&["+1", "resend"]),
    Entry::new("oxi.copy_protected", P, keys::Q_OXI_TOOLS_COPY)
        .section(keys::Q_OXI_TOOLS_SEC)
        .keywords(&["restricted", "protected", "noforwards"]),
    Entry::new("oxi.message_shots", P, keys::Q_OXI_TOOLS_SHOT)
        .section(keys::Q_OXI_TOOLS_SEC)
        .keywords(&["screenshot", "picture", "image"]),
];
