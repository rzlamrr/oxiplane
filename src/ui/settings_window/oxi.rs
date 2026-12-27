//! The Oxi page: its parts, and the rows for ghost mode, kept messages and
//! streamer mode.
#![deny(clippy::indexing_slicing)]

use super::rows::{danger_row, group, switch_row};
use super::{OxiApp, OxiPart};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::*;
use oxi::lang::{Key, keys, tr};
use oxi::oxi::OxiPrefs;

/// One switch of the page: its catalog id, its words and its setting.
struct Row {
    ids: &'static [&'static str],
    title: Key,
    about: Option<Key>,
    get: fn(&OxiPrefs) -> bool,
    set: fn(&mut OxiPrefs, bool),
}

const GHOST: [Row; 6] = [
    Row {
        ids: &["oxi.ghost"],
        title: keys::Q_OXI_GHOST,
        about: Some(keys::Q_OXI_GHOST_ABOUT),
        get: |prefs| prefs.ghost,
        set: |prefs, on| prefs.ghost = on,
    },
    Row {
        ids: &["oxi.hide_read"],
        title: keys::Q_OXI_HIDE_READ,
        about: None,
        get: |prefs| prefs.hide_read,
        set: |prefs, on| prefs.hide_read = on,
    },
    Row {
        ids: &["oxi.hide_stories"],
        title: keys::Q_OXI_HIDE_STORIES,
        about: None,
        get: |prefs| prefs.hide_story_views,
        set: |prefs, on| prefs.hide_story_views = on,
    },
    Row {
        ids: &["oxi.hide_online"],
        title: keys::Q_OXI_HIDE_ONLINE,
        about: None,
        get: |prefs| prefs.hide_online,
        set: |prefs, on| prefs.hide_online = on,
    },
    Row {
        ids: &["oxi.hide_typing"],
        title: keys::Q_OXI_HIDE_TYPING,
        about: None,
        get: |prefs| prefs.hide_typing,
        set: |prefs, on| prefs.hide_typing = on,
    },
    Row {
        ids: &["oxi.read_after_reply"],
        title: keys::Q_OXI_READ_AFTER_REPLY,
        about: Some(keys::Q_OXI_READ_AFTER_REPLY_ABOUT),
        get: |prefs| prefs.read_after_reply,
        set: |prefs, on| prefs.read_after_reply = on,
    },
];

const KEPT: [Row; 4] = [
    Row {
        ids: &["oxi.keep_deleted"],
        title: keys::Q_OXI_KEEP_DELETED,
        about: Some(keys::Q_OXI_KEEP_DELETED_ABOUT),
        get: |prefs| prefs.keep_deleted,
        set: |prefs, on| prefs.keep_deleted = on,
    },
    Row {
        ids: &["oxi.keep_from_bots"],
        title: keys::Q_OXI_KEEP_FROM_BOTS,
        about: Some(keys::Q_OXI_KEEP_FROM_BOTS_ABOUT),
        get: |prefs| prefs.keep_from_bots,
        set: |prefs, on| prefs.keep_from_bots = on,
    },
    Row {
        ids: &["oxi.keep_edits"],
        title: keys::Q_OXI_KEEP_EDITS,
        about: Some(keys::Q_OXI_KEEP_EDITS_ABOUT),
        get: |prefs| prefs.keep_edits,
        set: |prefs, on| prefs.keep_edits = on,
    },
    Row {
        ids: &["oxi.save_kept"],
        title: keys::Q_OXI_SAVE_KEPT,
        about: Some(keys::Q_OXI_SAVE_KEPT_ABOUT),
        get: |prefs| prefs.save_kept,
        set: |prefs, on| prefs.save_kept = on,
    },
];

const STREAMER: Row = Row {
    ids: &["oxi.streamer"],
    title: keys::Q_OXI_STREAMER,
    about: Some(if crate::ui::capture_block::CAPTURE_BLOCK_SUPPORTED {
        keys::Q_OXI_STREAMER_ABOUT
    } else {
        keys::Q_OXI_STREAMER_UNSUPPORTED
    }),
    get: |prefs| prefs.streamer,
    set: |prefs, on| prefs.streamer = on,
};

impl OxiApp {
    pub(super) fn oxi_page(&self, cx: &mut Context<Self>) -> Div {
        let page = div()
            .flex()
            .flex_col()
            .gap_6()
            .w_full()
            .child(self.oxi_part_tabs(cx));
        let page = match self.settings.oxi_part {
            OxiPart::Privacy => page
                .child(group(Some(tr(keys::Q_OXI_SEC_GHOST)), self.ghost_rows(cx)))
                .child(group(
                    Some(tr(keys::Q_OXI_SEC_STREAMER)),
                    [self.oxi_row(&STREAMER, cx)],
                ))
                .child(self.oxi_asked_group(cx)),
            OxiPart::Messages => {
                let mut kept: Vec<AnyElement> =
                    KEPT.iter().map(|row| self.oxi_row(row, cx)).collect();
                kept.extend(self.forget_kept_row(cx));
                page.child(group(Some(tr(keys::Q_OXI_SEC_KEPT)), kept))
                    .child(self.oxi_message_tools_group(cx))
                    .child(self.oxi_message_menu_group(cx))
                    .child(self.oxi_filters_group(cx))
            }
            OxiPart::Chats => page
                .children(self.oxi_display_groups(cx))
                .child(self.oxi_stickers_group(cx))
                .child(self.oxi_shown_group(cx)),
            OxiPart::Look => page.children(self.oxi_look_groups(cx)),
        };
        page.child(self.oxi_reset_group(cx))
    }

    /// "Delete everything kept", while this account keeps something.
    fn forget_kept_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (deleted, edited) = self.session()?.oxi.kept_counts();
        (deleted + edited > 0).then(|| {
            danger_row(
                "oxi.forget_kept",
                IconName::Trash,
                tr(keys::Q_OXI_FORGET_KEPT),
                cx.listener(|this, _, window, cx| this.ask_forget_all_kept(window, cx)),
                cx,
            )
        })
    }

    fn ghost_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut ghost: Vec<AnyElement> = GHOST.iter().map(|row| self.oxi_row(row, cx)).collect();
        ghost.push(self.separate_ghost_row(cx));
        ghost.extend(self.oxi_sending_rows(cx));
        ghost.push(
            div()
                .px_3()
                .py_2()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(tr(keys::Q_OXI_RISK))
                .into_any_element(),
        );
        ghost
    }

    fn separate_ghost_row(&self, cx: &mut Context<Self>) -> AnyElement {
        const ID: &str = "oxi.ghost_separate";
        let on = oxi::oxi::ghost::is_per_account();
        let about = if on {
            keys::Q_OXI_GHOST_SEPARATE_ON
        } else {
            keys::Q_OXI_GHOST_SEPARATE_ABOUT
        };
        let switch = switch_row(
            ID,
            tr(keys::Q_OXI_GHOST_SEPARATE),
            Some(tr(about)),
            on,
            cx.listener(|this, &on: &bool, _, cx| this.set_separate_ghost(on, cx)),
            cx,
        );
        self.setting_spot(&[ID], switch, cx)
    }

    fn oxi_row(&self, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let set = row.set;
        let id = row.ids.first().copied().unwrap_or_default();
        let switch = switch_row(
            id,
            tr(row.title),
            row.about.map(tr),
            (row.get)(&self.oxi_prefs()),
            cx.listener(move |this, &on: &bool, _, cx| {
                this.set_oxi_prefs(cx, |prefs| set(prefs, on));
            }),
            cx,
        );
        self.setting_spot(row.ids, switch, cx)
    }
}
