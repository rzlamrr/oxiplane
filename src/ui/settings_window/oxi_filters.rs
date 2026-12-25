//! The message filters group of the Oxi page. The lists and the editor
//! are a box over it (`ui/oxi_filters.rs`).
#![deny(clippy::indexing_slicing)]

use super::QuillApp;
use super::rows::{group, link_row, switch_row};
use gpui_kit::*;
use quill::lang::{Key, keys, tr};
use quill::oxi::filters::Rules;

struct Row {
    ids: &'static [&'static str],
    title: Key,
    about: Key,
    get: fn(&Rules) -> bool,
    set: fn(&mut Rules, bool),
}

const ROWS: [Row; 3] = [
    Row {
        ids: &["oxi.filters"],
        title: keys::Q_OXI_FILTERS_ON,
        about: keys::Q_OXI_FILTERS_ON_ABOUT,
        get: |rules| rules.enabled,
        set: |rules, on| rules.enabled = on,
    },
    Row {
        ids: &["oxi.filters_in_chats"],
        title: keys::Q_OXI_FILTERS_IN_CHATS,
        about: keys::Q_OXI_FILTERS_IN_CHATS_ABOUT,
        get: |rules| rules.enabled_in_chats,
        set: |rules, on| rules.enabled_in_chats = on,
    },
    Row {
        ids: &["oxi.filters_blocked"],
        title: keys::Q_OXI_FILTERS_BLOCKED,
        about: keys::Q_OXI_FILTERS_BLOCKED_ABOUT,
        get: |rules| rules.hide_from_blocked,
        set: |rules, on| rules.hide_from_blocked = on,
    },
];

impl QuillApp {
    pub(super) fn oxi_filters_group(&self, cx: &mut Context<Self>) -> AnyElement {
        let engine = quill::oxi::filters::current();
        let rules = engine.rules();
        let mut rows: Vec<AnyElement> = ROWS
            .iter()
            .map(|row| {
                let set = row.set;
                let switch = switch_row(
                    row.ids.first().copied().unwrap_or_default(),
                    tr(row.title),
                    Some(tr(row.about)),
                    (row.get)(rules),
                    cx.listener(move |this, &on: &bool, _, cx| {
                        this.change_message_filters(cx, |rules| set(rules, on));
                    }),
                    cx,
                );
                self.setting_spot(row.ids, switch, cx)
            })
            .collect();
        let count = rules.filters.len();
        let list = link_row(
            "oxi.filters_list",
            tr(keys::Q_OXI_FILTERS_LIST),
            (count > 0).then(|| count.to_string().into()),
            cx.listener(|this, _, _, cx| this.open_message_filters(None, cx)),
            cx,
        );
        rows.push(self.setting_spot(&["oxi.filters_list"], list, cx));
        group(Some(tr(keys::Q_OXI_SEC_FILTERS)), rows).into_any_element()
    }
}
