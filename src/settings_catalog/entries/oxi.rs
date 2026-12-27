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
    Entry::new("oxi.ghost_separate", P, keys::Q_OXI_GHOST_SEPARATE)
        .section(keys::Q_OXI_SEC_GHOST)
        .keywords(&["multiple accounts", "per account"]),
    Entry::new("oxi.send_silent", P, keys::SEND_SILENT_MESSAGE)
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
    Entry::new("oxi.keep_from_bots", P, keys::Q_OXI_KEEP_FROM_BOTS).section(keys::Q_OXI_SEC_KEPT),
    Entry::new("oxi.keep_edits", P, keys::Q_OXI_KEEP_EDITS).section(keys::Q_OXI_SEC_KEPT),
    Entry::new("oxi.save_kept", P, keys::Q_OXI_SAVE_KEPT)
        .section(keys::Q_OXI_SEC_KEPT)
        .keywords(&["database", "save", "clear", "delete", "storage"]),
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
    Entry::new("oxi.same_forum_corners", P, keys::Q_OXI_LOOK_FORUM_CORNERS)
        .section(keys::Q_OXI_LOOK_SEC_MESSAGES)
        .keywords(&["forum", "avatar", "single corner radius"]),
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
    Entry::new(
        "oxi.channel_reactions",
        P,
        keys::Q_OXI_DISPLAY_REACTIONS_CHANNELS,
    )
    .section(keys::NOTIFICATION_REACTIONS)
    .keywords(&["emoji", "likes"]),
    Entry::new(
        "oxi.group_reactions",
        P,
        keys::Q_OXI_DISPLAY_REACTIONS_GROUPS,
    )
    .section(keys::NOTIFICATION_REACTIONS)
    .keywords(&["emoji", "likes"]),
    Entry::new(
        "oxi.private_reactions",
        P,
        keys::Q_OXI_DISPLAY_REACTIONS_PRIVATE,
    )
    .section(keys::NOTIFICATION_REACTIONS)
    .keywords(&["emoji", "likes"]),
    Entry::new("oxi.side_share", P, keys::Q_OXI_DISPLAY_SHARE)
        .section(keys::Q_OXI_DISPLAY_SEC_CHATS)
        .keywords(&["forward", "fast share"]),
    Entry::new("oxi.forward_counts", P, keys::Q_OXI_DISPLAY_FORWARD_COUNTS)
        .section(keys::Q_OXI_DISPLAY_SEC_CHATS)
        .keywords(&["shares", "counter"]),
    Entry::new("oxi.premium_marks", P, keys::Q_OXI_DISPLAY_PREMIUM)
        .section(keys::Q_OXI_DISPLAY_SEC_CHATS)
        .keywords(&["badge"]),
    Entry::new("oxi.plain_replies", P, keys::Q_OXI_DISPLAY_REPLIES)
        .section(keys::Q_OXI_DISPLAY_SEC_CHATS)
        .keywords(&["quote", "colorful"]),
    Entry::new("oxi.fade_deleted", P, keys::Q_OXI_DISPLAY_FADE)
        .section(keys::Q_OXI_DISPLAY_SEC_CHATS)
        .keywords(&["translucent", "transparent"]),
    Entry::new("oxi.channel_bar", P, keys::Q_OXI_DISPLAY_CHANNEL_BAR)
        .section(keys::Q_OXI_DISPLAY_SEC_CHATS)
        .keywords(&["bottom button", "discuss", "mute"]),
    Entry::new("oxi.admin_buttons", P, keys::Q_OXI_DISPLAY_ADMIN_BUTTONS)
        .section(keys::Q_OXI_DISPLAY_SEC_CHATS)
        .keywords(&["recent actions", "administrators", "event log", "header"]),
    Entry::new("oxi.greeting_sticker", P, keys::Q_OXI_DISPLAY_GREETING)
        .section(keys::Q_OXI_DISPLAY_SEC_CHATS)
        .keywords(&["hello"]),
    Entry::new("oxi.ask_links", P, keys::Q_OXI_DISPLAY_LINKS)
        .section(keys::Q_OXI_DISPLAY_SEC_CHATS)
        .keywords(&["url", "confirm", "warning"]),
    Entry::new("oxi.all_chats_tab", P, keys::Q_OXI_DISPLAY_ALL_CHATS)
        .section(keys::Q_OXI_DISPLAY_SEC_LIST)
        .keywords(&["folder", "hide"]),
    Entry::new(
        "oxi.folder_counters",
        P,
        keys::Q_OXI_DISPLAY_FOLDER_COUNTERS,
    )
    .section(keys::Q_OXI_DISPLAY_SEC_LIST)
    .keywords(&["badge"]),
    Entry::new("oxi.icon_count", P, keys::Q_OXI_DISPLAY_ICON_COUNT)
        .section(keys::Q_OXI_DISPLAY_SEC_LIST)
        .keywords(&["badge", "taskbar", "dock", "tray"]),
    Entry::new("oxi.added_stickers", P, keys::Q_OXI_ADDED_STICKERS)
        .section(keys::Q_MISC_STICKERS)
        .keywords(&["installed", "panel", "public"]),
    Entry::new("oxi.recent_stickers", P, keys::Q_OXI_RECENT_STICKERS)
        .section(keys::Q_MISC_STICKERS)
        .keywords(&["unlimited", "panel", "used"]),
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
    Entry::new("oxi.reset", P, keys::Q_OXI_RESET).keywords(&["default", "restore"]),
];
