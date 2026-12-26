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
    Entry::new("oxi.send_silent", P, keys::Q_OXI_SENDING_SOUND)
        .section(keys::Q_OXI_SEC_GHOST)
        .keywords(&["silent", "notification", "mute"]),
    Entry::new("oxi.send_later", P, keys::Q_OXI_SENDING_DELAY)
        .section(keys::Q_OXI_SEC_GHOST)
        .keywords(&["schedule", "delay", "online"]),
    Entry::new("oxi.ask_story", P, keys::Q_OXI_SENDING_STORY)
        .section(keys::Q_OXI_SEC_GHOST)
        .keywords(&["confirm", "seen"]),
    Entry::new("oxi.keep_deleted", P, keys::Q_OXI_KEEP_DELETED)
        .section(keys::Q_OXI_SEC_KEPT)
        .keywords(&["anti-recall", "antirevoke", "unsend"]),
    Entry::new("oxi.keep_edits", P, keys::Q_OXI_KEEP_EDITS).section(keys::Q_OXI_SEC_KEPT),
    Entry::new("oxi.streamer", P, keys::Q_OXI_STREAMER)
        .section(keys::Q_OXI_SEC_STREAMER)
        .keywords(&["obs", "record", "screenshot"]),
    Entry::new("oxi.copy_protected", P, keys::Q_OXI_TOOLS_COPY)
        .section(keys::Q_OXI_TOOLS_SEC)
        .keywords(&["restricted", "protected", "noforwards"]),
    Entry::new("oxi.message_shots", P, keys::Q_OXI_TOOLS_SHOT)
        .section(keys::Q_OXI_TOOLS_SEC)
        .keywords(&["screenshot", "picture", "image"]),
    Entry::new("oxi.bubble_radius", P, keys::Q_OXI_LOOK_BUBBLE_RADIUS)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGES)
        .keywords(&["bubble", "radius", "rounded"]),
    Entry::new("oxi.remove_tail", P, keys::Q_OXI_LOOK_REMOVE_TAIL)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGES)
        .keywords(&["bubble", "tail"]),
    Entry::new("oxi.avatar_corners", P, keys::Q_OXI_LOOK_AVATAR_CORNERS)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGES)
        .keywords(&["avatar", "userpic", "radius", "square"]),
    Entry::new("oxi.mono_font", P, keys::Q_OXI_LOOK_MONO_FONT)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGES)
        .keywords(&["monospace", "typeface"]),
    Entry::new("oxi.mark_icons", P, keys::Q_OXI_LOOK_MARK_ICONS)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGES)
        .keywords(&["pencil", "trash"]),
    Entry::new("oxi.edited_mark", P, keys::Q_OXI_LOOK_EDITED_MARK)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGES),
    Entry::new("oxi.deleted_mark", P, keys::Q_OXI_LOOK_DELETED_MARK)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGES),
    Entry::new("oxi.menu_tiles", P, keys::Q_OXI_LOOK_SEC_MENU)
        .keywords(&["hide", "drawer", "tiles"]),
    Entry::new("oxi.tray_rows", P, keys::Q_OXI_LOOK_SEC_TRAY)
        .keywords(&["hide", "tray", "ghost", "streamer"]),
    Entry::new("oxi.composer_buttons", P, keys::Q_OXI_LOOK_SEC_COMPOSER).keywords(&[
        "hide",
        "attach",
        "emoji",
        "microphone",
        "composer",
    ]),
    Entry::new("oxi.menu_reactions", P, keys::MANAGE_PEER_REACTIONS)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGE_MENU)
        .keywords(&["hide", "context menu"]),
    Entry::new("oxi.menu_views", P, keys::Q_OXI_LOOK_VIEWS)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGE_MENU)
        .keywords(&["hide", "seen", "context menu"]),
    Entry::new("oxi.message_details", P, keys::Q_OXI_DETAILS_TITLE)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGE_MENU)
        .keywords(&["id", "info", "datacenter"]),
    Entry::new("oxi.message_repeat", P, keys::Q_OXI_REPEAT_MESSAGE)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGE_MENU)
        .keywords(&["+1", "resend"]),
    Entry::new("oxi.menu_user_messages", P, keys::Q_OXI_USER_MESSAGES)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGE_MENU)
        .keywords(&["search", "from", "context menu"]),
    Entry::new("oxi.menu_hide_message", P, keys::Q_OXI_HIDE_MESSAGE)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGE_MENU)
        .keywords(&["context menu"]),
    Entry::new("oxi.menu_filters", P, keys::Q_OXI_MENU_FILTERS)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGE_MENU)
        .keywords(&["regex", "shadow ban", "context menu"]),
    Entry::new("oxi.peer_id", P, keys::Q_OXI_PEER_ID_ROW)
        .section(keys::Q_OXI_SEC_SHOW)
        .keywords(&["user id", "chat id", "bot api"]),
    Entry::new("oxi.message_seconds", P, keys::Q_OXI_SECONDS)
        .section(keys::Q_OXI_SEC_SHOW)
        .keywords(&["timestamp", "clock"]),
    Entry::new("oxi.hide_stories_all", P, keys::Q_OXI_NO_STORIES).section(keys::Q_OXI_SEC_SHOW),
    Entry::new("oxi.hide_ads", P, keys::Q_OXI_NO_ADS)
        .section(keys::Q_OXI_SEC_SHOW)
        .keywords(&["sponsored", "promoted"]),
    Entry::new("oxi.collapse_similar", P, keys::Q_OXI_COLLAPSE_SIMILAR)
        .section(keys::Q_OXI_SEC_SHOW),
    Entry::new("oxi.hide_similar", P, keys::Q_OXI_NO_SIMILAR)
        .section(keys::Q_OXI_SEC_SHOW)
        .keywords(&["recommendations"]),
    Entry::new("oxi.local_premium", P, keys::Q_OXI_LOCAL_PREMIUM)
        .section(keys::Q_OXI_SEC_SHOW)
        .keywords(&["star", "badge"]),
    Entry::new("oxi.ask_sticker", P, keys::Q_OXI_ASK_STICKER)
        .section(keys::Q_OXI_SEC_ASK)
        .keywords(&["confirm"]),
    Entry::new("oxi.ask_gif", P, keys::Q_OXI_ASK_GIF)
        .section(keys::Q_OXI_SEC_ASK)
        .keywords(&["confirm"]),
    Entry::new("oxi.ask_voice", P, keys::Q_OXI_ASK_VOICE)
        .section(keys::Q_OXI_SEC_ASK)
        .keywords(&["confirm"]),
    Entry::new("oxi.ask_round", P, keys::Q_OXI_ASK_ROUND)
        .section(keys::Q_OXI_SEC_ASK)
        .keywords(&["confirm"]),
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
