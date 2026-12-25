//! The small options on the Oxi page: what is shown or hidden, and what
//! is asked about before it is sent.
#![deny(clippy::indexing_slicing)]

use super::QuillApp;
use super::rows::{group, switch_row};
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use quill::lang::{Key, keys, tr};
use quill::oxi::options::{self, PeerIdDisplay, SmallOptions};

/// One switch: its catalog id, its words and its option.
struct Row {
    ids: &'static [&'static str],
    title: Key,
    about: Option<Key>,
    get: fn(&SmallOptions) -> bool,
    set: fn(&mut SmallOptions, bool),
}

const SHOWN: [Row; 6] = [
    Row {
        ids: &["oxi.message_seconds"],
        title: keys::Q_OXI_SECONDS,
        about: None,
        get: |options| options.show_message_seconds,
        set: |options, on| options.show_message_seconds = on,
    },
    Row {
        ids: &["oxi.hide_stories_all"],
        title: keys::Q_OXI_NO_STORIES,
        about: Some(keys::Q_OXI_NO_STORIES_ABOUT),
        get: |options| options.disable_stories,
        set: |options, on| options.disable_stories = on,
    },
    Row {
        ids: &["oxi.hide_ads"],
        title: keys::Q_OXI_NO_ADS,
        about: Some(keys::Q_OXI_NO_ADS_ABOUT),
        get: |options| options.disable_ads,
        set: |options, on| options.disable_ads = on,
    },
    Row {
        ids: &["oxi.collapse_similar"],
        title: keys::Q_OXI_COLLAPSE_SIMILAR,
        about: None,
        get: |options| options.collapse_similar_channels,
        set: |options, on| options.collapse_similar_channels = on,
    },
    Row {
        ids: &["oxi.hide_similar"],
        title: keys::Q_OXI_NO_SIMILAR,
        about: None,
        get: |options| options.hide_similar_channels,
        set: |options, on| options.hide_similar_channels = on,
    },
    Row {
        ids: &["oxi.local_premium"],
        title: keys::Q_OXI_LOCAL_PREMIUM,
        about: Some(keys::Q_OXI_LOCAL_PREMIUM_ABOUT),
        get: |options| options.local_premium,
        set: |options, on| options.local_premium = on,
    },
];

const ASKED: [Row; 4] = [
    Row {
        ids: &["oxi.ask_sticker"],
        title: keys::Q_OXI_ASK_STICKER,
        about: None,
        get: |options| options.sticker_confirmation,
        set: |options, on| options.sticker_confirmation = on,
    },
    Row {
        ids: &["oxi.ask_gif"],
        title: keys::Q_OXI_ASK_GIF,
        about: None,
        get: |options| options.gif_confirmation,
        set: |options, on| options.gif_confirmation = on,
    },
    Row {
        ids: &["oxi.ask_voice"],
        title: keys::Q_OXI_ASK_VOICE,
        about: None,
        get: |options| options.voice_confirmation,
        set: |options, on| options.voice_confirmation = on,
    },
    Row {
        ids: &["oxi.ask_round"],
        title: keys::Q_OXI_ASK_ROUND,
        about: None,
        get: |options| options.round_confirmation,
        set: |options, on| options.round_confirmation = on,
    },
];

/// The choices of "ID in profiles", in order.
const PEER_IDS: [(PeerIdDisplay, &str, Key); 3] = [
    (
        PeerIdDisplay::Hidden,
        "hidden",
        keys::COMMUNITY_VISIBILITY_HIDDEN,
    ),
    (
        PeerIdDisplay::TelegramApi,
        "telegram",
        keys::Q_OXI_PEER_ID_TELEGRAM,
    ),
    (PeerIdDisplay::BotApi, "bot", keys::Q_OXI_PEER_ID_BOT),
];

impl QuillApp {
    pub(super) fn oxi_options_groups(&self, cx: &mut Context<Self>) -> Div {
        let mut shown = vec![self.peer_id_choice_row(cx)];
        shown.extend(SHOWN.iter().map(|row| self.oxi_option_row(row, cx)));
        let asked: Vec<AnyElement> = ASKED
            .iter()
            .map(|row| self.oxi_option_row(row, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_6()
            .w_full()
            .child(group(Some(tr(keys::Q_OXI_SEC_SHOW)), shown))
            .child(group(Some(tr(keys::Q_OXI_SEC_ASK)), asked))
    }

    fn oxi_option_row(&self, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let set = row.set;
        let id = row.ids.first().copied().unwrap_or_default();
        let switch = switch_row(
            id,
            tr(row.title),
            row.about.map(tr),
            (row.get)(&options::current()),
            cx.listener(move |this, &on: &bool, _, cx| {
                this.set_oxi_options(cx, |options| set(options, on));
            }),
            cx,
        );
        self.setting_spot(row.ids, switch, cx)
    }

    fn peer_id_choice_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let current = options::current().show_peer_id;
        let segments = PEER_IDS.iter().map(|&(choice, name, label)| {
            Button::new(SharedString::from(format!("oxi-peer-id-{name}")))
                .label(tr(label))
                .selected(current == choice)
                .when(current == choice, |button| button.primary())
        });
        let control = ButtonGroup::new("oxi-peer-id")
            .small()
            .children(segments)
            .on_click(cx.listener(|this, picked: &Vec<usize>, _, cx| {
                let choice = picked.first().and_then(|&index| PEER_IDS.get(index));
                if let Some(&(choice, ..)) = choice {
                    this.set_oxi_options(cx, |options| options.show_peer_id = choice);
                }
            }));
        let row = div()
            .flex()
            .items_center()
            .gap_3()
            .w_full()
            .min_h(px(40.))
            .px_3()
            .py_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().child(tr(keys::Q_OXI_PEER_ID_ROW)))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(tr(keys::Q_OXI_PEER_ID_ROW_ABOUT)),
                    ),
            )
            .child(control)
            .into_any_element();
        self.setting_spot(&["oxi.peer_id"], row, cx)
    }

    /// The single funnel for the small options: change, persist, redraw
    /// every window.
    fn set_oxi_options(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut SmallOptions)) {
        let before = options::current();
        let mut after = before;
        f(&mut after);
        options::install(after);
        options::save(&Self::appearance_paths(), &after);
        if before.disable_stories && !after.disable_stories {
            self.load_stories_again();
        }
        if before.disable_ads && !after.disable_ads {
            self.load_newsfeed_ads();
        }
        cx.notify();
        cx.refresh_windows();
    }

    /// Nothing was asked for while stories were hidden.
    fn load_stories_again(&mut self) {
        if let Some(live) = self.live.as_mut() {
            live.driver.load_stories_shown_again();
        }
        for client in self.background.clients_mut().iter_mut() {
            if let Some(live) = client.live_mut() {
                live.driver.load_stories_shown_again();
            }
        }
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "oxi_options_tests.rs"]
mod tests;
