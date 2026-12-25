//! The message tools' group on the features page. What a message shot shows
//! is chosen in its own box (`message_tools::shot`).
#![deny(clippy::indexing_slicing)]

use super::QuillApp;
use super::rows::{group, switch_row};
use gpui_kit::*;
use quill::lang::{Key, keys, tr};
use quill::oxi::tools::ToolPrefs;

/// One switch: its catalog id, its words and its setting.
struct Row {
    ids: &'static [&'static str],
    title: Key,
    about: Key,
    get: fn(&ToolPrefs) -> bool,
    set: fn(&mut ToolPrefs, bool),
}

const ROWS: [Row; 4] = [
    Row {
        ids: &["oxi.message_details"],
        title: keys::Q_OXI_TOOLS_DETAILS,
        about: keys::Q_OXI_TOOLS_DETAILS_ABOUT,
        get: |prefs| prefs.details,
        set: |prefs, on| prefs.details = on,
    },
    Row {
        ids: &["oxi.message_repeat"],
        title: keys::Q_OXI_TOOLS_REPEAT,
        about: keys::Q_OXI_TOOLS_REPEAT_ABOUT,
        get: |prefs| prefs.repeat,
        set: |prefs, on| prefs.repeat = on,
    },
    Row {
        ids: &["oxi.copy_protected"],
        title: keys::Q_OXI_TOOLS_COPY,
        about: keys::Q_OXI_TOOLS_COPY_ABOUT,
        get: |prefs| prefs.copy_protected,
        set: |prefs, on| prefs.copy_protected = on,
    },
    Row {
        ids: &["oxi.message_shots"],
        title: keys::Q_OXI_TOOLS_SHOT,
        about: keys::Q_OXI_TOOLS_SHOT_ABOUT,
        get: |prefs| prefs.shot,
        set: |prefs, on| prefs.shot = on,
    },
];

impl QuillApp {
    pub(super) fn oxi_message_tools_group(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = quill::oxi::tools::prefs();
        let rows: Vec<AnyElement> = ROWS
            .iter()
            .map(|row| {
                let set = row.set;
                let id = row.ids.first().copied().unwrap_or_default();
                let switch = switch_row(
                    id,
                    tr(row.title),
                    Some(tr(row.about)),
                    (row.get)(&prefs),
                    cx.listener(move |this, &on: &bool, _, cx| {
                        this.set_tool_prefs(cx, |prefs| set(prefs, on));
                    }),
                    cx,
                );
                self.setting_spot(row.ids, switch, cx)
            })
            .collect();
        group(Some(tr(keys::Q_OXI_TOOLS_SEC)), rows)
    }
}
