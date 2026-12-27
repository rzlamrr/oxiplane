//! What chats, the chat list and the app's icon show, on the Oxi page.
#![deny(clippy::indexing_slicing)]

use super::OxiApp;
use super::rows::{choice_row, group, switch_row};
use gpui_kit::component::button::*;
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use oxi::lang::{Key, keys, tr};
use oxi::oxi::display::{self, ChannelButton, DisplayPrefs};

fn channel_choice(choice: ChannelButton) -> (&'static str, Key) {
    match choice {
        ChannelButton::Discuss => ("oxi-channel-discuss", keys::Q_PEOPLE_DISCUSS),
        ChannelButton::Mute => ("oxi-channel-mute", keys::MUTE_MENU_MUTE),
        ChannelButton::Hidden => ("oxi-channel-none", keys::Q_OXI_DISPLAY_CHANNEL_BAR_NONE),
    }
}

/// One switch: its catalog id, its words and its option.
struct Row {
    ids: &'static [&'static str],
    title: Key,
    about: Option<Key>,
    get: fn(&DisplayPrefs) -> bool,
    set: fn(&mut DisplayPrefs, bool),
}

const REACTIONS: [Row; 3] = [
    Row {
        ids: &["oxi.channel_reactions"],
        title: keys::Q_OXI_DISPLAY_REACTIONS_CHANNELS,
        about: None,
        get: |prefs| prefs.channel_reactions,
        set: |prefs, on| prefs.channel_reactions = on,
    },
    Row {
        ids: &["oxi.group_reactions"],
        title: keys::Q_OXI_DISPLAY_REACTIONS_GROUPS,
        about: None,
        get: |prefs| prefs.group_reactions,
        set: |prefs, on| prefs.group_reactions = on,
    },
    Row {
        ids: &["oxi.private_reactions"],
        title: keys::Q_OXI_DISPLAY_REACTIONS_PRIVATE,
        about: Some(keys::Q_OXI_DISPLAY_REACTIONS_ABOUT),
        get: |prefs| prefs.private_reactions,
        set: |prefs, on| prefs.private_reactions = on,
    },
];

const CHATS: [Row; 8] = [
    Row {
        ids: &["oxi.side_share"],
        title: keys::Q_OXI_DISPLAY_SHARE,
        about: None,
        get: |prefs| prefs.side_share,
        set: |prefs, on| prefs.side_share = on,
    },
    Row {
        ids: &["oxi.forward_counts"],
        title: keys::Q_OXI_DISPLAY_FORWARD_COUNTS,
        about: None,
        get: |prefs| prefs.forward_counts,
        set: |prefs, on| prefs.forward_counts = on,
    },
    Row {
        ids: &["oxi.premium_marks"],
        title: keys::Q_OXI_DISPLAY_PREMIUM,
        about: Some(keys::Q_OXI_DISPLAY_PREMIUM_ABOUT),
        get: |prefs| prefs.premium_marks,
        set: |prefs, on| prefs.premium_marks = on,
    },
    Row {
        ids: &["oxi.plain_replies"],
        title: keys::Q_OXI_DISPLAY_REPLIES,
        about: Some(keys::Q_OXI_DISPLAY_REPLIES_ABOUT),
        get: |prefs| prefs.plain_replies,
        set: |prefs, on| prefs.plain_replies = on,
    },
    Row {
        ids: &["oxi.fade_deleted"],
        title: keys::Q_OXI_DISPLAY_FADE,
        about: None,
        get: |prefs| prefs.fade_deleted,
        set: |prefs, on| prefs.fade_deleted = on,
    },
    Row {
        ids: &["oxi.admin_buttons"],
        title: keys::Q_OXI_DISPLAY_ADMIN_BUTTONS,
        about: Some(keys::Q_OXI_DISPLAY_ADMIN_BUTTONS_ABOUT),
        get: |prefs| prefs.admin_buttons,
        set: |prefs, on| prefs.admin_buttons = on,
    },
    Row {
        ids: &["oxi.greeting_sticker"],
        title: keys::Q_OXI_DISPLAY_GREETING,
        about: None,
        get: |prefs| prefs.greeting_sticker,
        set: |prefs, on| prefs.greeting_sticker = on,
    },
    Row {
        ids: &["oxi.ask_links"],
        title: keys::Q_OXI_DISPLAY_LINKS,
        about: Some(keys::Q_OXI_DISPLAY_LINKS_ABOUT),
        get: |prefs| prefs.ask_before_links,
        set: |prefs, on| prefs.ask_before_links = on,
    },
];

const LIST: [Row; 3] = [
    Row {
        ids: &["oxi.all_chats_tab"],
        title: keys::Q_OXI_DISPLAY_ALL_CHATS,
        about: Some(keys::Q_OXI_DISPLAY_ALL_CHATS_ABOUT),
        get: |prefs| prefs.all_chats_tab,
        set: |prefs, on| prefs.all_chats_tab = on,
    },
    Row {
        ids: &["oxi.folder_counters"],
        title: keys::Q_OXI_DISPLAY_FOLDER_COUNTERS,
        about: None,
        get: |prefs| prefs.folder_counters,
        set: |prefs, on| prefs.folder_counters = on,
    },
    Row {
        ids: &["oxi.icon_count"],
        title: keys::Q_OXI_DISPLAY_ICON_COUNT,
        about: None,
        get: |prefs| prefs.icon_count,
        set: |prefs, on| prefs.icon_count = on,
    },
];

impl OxiApp {
    pub(super) fn oxi_display_groups(&self, cx: &mut Context<Self>) -> [GroupBox; 3] {
        [
            (keys::NOTIFICATION_REACTIONS, REACTIONS.as_slice(), None),
            (
                keys::Q_OXI_DISPLAY_SEC_CHATS,
                CHATS.as_slice(),
                Some(self.channel_button_row(cx)),
            ),
            (keys::Q_OXI_DISPLAY_SEC_LIST, LIST.as_slice(), None),
        ]
        .map(|(title, rows, first)| {
            let mut first: Vec<AnyElement> = first.into_iter().collect();
            first.extend(rows.iter().map(|row| self.oxi_display_row(row, cx)));
            let rows = first;
            group(Some(tr(title)), rows)
        })
    }

    /// Which button fills the bar under a channel.
    fn channel_button_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let now = display::current().channel_bar;
        let segments = ChannelButton::ALL.map(|choice| {
            let (id, label) = channel_choice(choice);
            let current = choice == now;
            Button::new(id)
                .label(tr(label))
                .selected(current)
                .when(current, |button| button.primary())
        });
        let choices = ButtonGroup::new("oxi-channel-bar")
            .small()
            .children(segments)
            .on_click(cx.listener(|this, picked: &Vec<usize>, _, cx| {
                let choice = picked.first().and_then(|&at| ChannelButton::ALL.get(at));
                if let Some(&choice) = choice {
                    this.set_display_prefs(cx, |prefs| prefs.channel_bar = choice);
                }
            }));
        let row = choice_row(
            tr(keys::Q_OXI_DISPLAY_CHANNEL_BAR),
            Some(tr(keys::Q_OXI_DISPLAY_CHANNEL_BAR_ABOUT)),
            choices,
            cx,
        );
        self.setting_spot(&["oxi.channel_bar"], row, cx)
    }

    fn oxi_display_row(&self, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let set = row.set;
        let id = row.ids.first().copied().unwrap_or_default();
        let switch = switch_row(
            id,
            tr(row.title),
            row.about.map(tr),
            (row.get)(&display::current()),
            cx.listener(move |this, &on: &bool, _, cx| {
                this.set_display_prefs(cx, |prefs| set(prefs, on));
            }),
            cx,
        );
        self.setting_spot(row.ids, switch, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::{CHATS, LIST, REACTIONS, Row};
    use oxi::oxi::display::DisplayPrefs;

    /// Each row changes its own option and no other.
    #[test]
    fn every_row_has_an_option_of_its_own() {
        let rows: Vec<&Row> = REACTIONS.iter().chain(&CHATS).chain(&LIST).collect();
        let before = DisplayPrefs::DEFAULT;
        for (at, row) in rows.iter().enumerate() {
            let mut prefs = before;
            (row.set)(&mut prefs, !(row.get)(&before));
            for (other, read) in rows.iter().enumerate() {
                let changed = (read.get)(&prefs) != (read.get)(&before);
                assert_eq!(changed, at == other, "{:?}", read.ids);
            }
        }
    }
}
