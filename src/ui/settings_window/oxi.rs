//! The Oxi page: ghost mode, kept messages and streamer mode.
#![deny(clippy::indexing_slicing)]

use super::OxiApp;
use super::rows::{group, switch_row};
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

const KEPT: [Row; 2] = [
    Row {
        ids: &["oxi.keep_deleted"],
        title: keys::Q_OXI_KEEP_DELETED,
        about: Some(keys::Q_OXI_KEEP_DELETED_ABOUT),
        get: |prefs| prefs.keep_deleted,
        set: |prefs, on| prefs.keep_deleted = on,
    },
    Row {
        ids: &["oxi.keep_edits"],
        title: keys::Q_OXI_KEEP_EDITS,
        about: Some(keys::Q_OXI_KEEP_EDITS_ABOUT),
        get: |prefs| prefs.keep_edits,
        set: |prefs, on| prefs.keep_edits = on,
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
        let mut ghost: Vec<AnyElement> = GHOST.iter().map(|row| self.oxi_row(row, cx)).collect();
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
        let kept: Vec<AnyElement> = KEPT.iter().map(|row| self.oxi_row(row, cx)).collect();
        let streamer = self.oxi_row(&STREAMER, cx);
        div()
            .flex()
            .flex_col()
            .gap_6()
            .w_full()
            .child(group(Some(tr(keys::Q_OXI_SEC_GHOST)), ghost))
            .child(group(Some(tr(keys::Q_OXI_SEC_KEPT)), kept))
            .child(group(Some(tr(keys::Q_OXI_SEC_STREAMER)), [streamer]))
            .child(self.oxi_message_tools_group(cx))
            .children(self.oxi_look_groups(cx))
            .child(self.oxi_options_groups(cx))
            .child(self.oxi_filters_group(cx))
    }

    fn oxi_row(&self, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let set = row.set;
        let id = row.ids.first().copied().unwrap_or_default();
        let switch = switch_row(
            id,
            tr(row.title),
            row.about.map(tr),
            (row.get)(&oxi::oxi::prefs()),
            cx.listener(move |this, &on: &bool, _, cx| {
                this.set_oxi_prefs(cx, |prefs| set(prefs, on));
            }),
            cx,
        );
        self.setting_spot(row.ids, switch, cx)
    }
}
