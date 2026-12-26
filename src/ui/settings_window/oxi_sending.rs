//! How messages go out, on the Oxi page's ghost mode group: without sound, a
//! little later, and the question before a story.
#![deny(clippy::indexing_slicing)]

use super::OxiApp;
use super::rows::{choice_row, switch_row};
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use oxi::lang::{Key, keys, tr};
use oxi::oxi::sending::{self, SendingPrefs, WithoutSound};

/// One switch: its catalog id, its words and its option.
struct Row {
    ids: &'static [&'static str],
    title: Key,
    about: Key,
    get: fn(&SendingPrefs) -> bool,
    set: fn(&mut SendingPrefs, bool),
}

const ROWS: [Row; 2] = [
    Row {
        ids: &["oxi.send_later"],
        title: keys::Q_OXI_SENDING_DELAY,
        about: keys::Q_OXI_SENDING_DELAY_ABOUT,
        get: |prefs| prefs.delay,
        set: |prefs, on| prefs.delay = on,
    },
    Row {
        ids: &["oxi.ask_story"],
        title: keys::Q_OXI_SENDING_STORY,
        about: keys::Q_OXI_SENDING_STORY_ABOUT,
        get: |prefs| prefs.ask_before_story,
        set: |prefs, on| prefs.ask_before_story = on,
    },
];

fn sound_choice(choice: WithoutSound) -> (&'static str, Key) {
    match choice {
        WithoutSound::Never => ("oxi-silent-never", keys::LOCAL_STORAGE_LIMIT_NEVER),
        WithoutSound::GhostMode => ("oxi-silent-ghost", keys::Q_OXI_SENDING_SOUND_GHOST),
        WithoutSound::Always => ("oxi-silent-always", keys::Q_OXI_LOOK_ALWAYS),
    }
}

impl OxiApp {
    /// The single funnel for these options: change, persist, redraw.
    pub(in crate::ui) fn set_sending_prefs(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut SendingPrefs),
    ) {
        let mut prefs = sending::current();
        f(&mut prefs);
        sending::set(prefs);
        sending::save(&Self::appearance_paths(), &prefs);
        cx.notify();
        cx.refresh_windows();
    }

    pub(super) fn oxi_sending_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let prefs = sending::current();
        let segments = WithoutSound::ALL.map(|choice| {
            let (id, label) = sound_choice(choice);
            let current = choice == prefs.without_sound;
            Button::new(id)
                .label(tr(label))
                .selected(current)
                .when(current, |button| button.primary())
        });
        let sound = ButtonGroup::new("oxi-send-silent")
            .small()
            .children(segments)
            .on_click(cx.listener(|this, picked: &Vec<usize>, _, cx| {
                let choice = picked.first().and_then(|&at| WithoutSound::ALL.get(at));
                if let Some(&choice) = choice {
                    this.set_sending_prefs(cx, |prefs| prefs.without_sound = choice);
                }
            }));
        let sound = choice_row(
            tr(keys::SEND_SILENT_MESSAGE),
            Some(tr(keys::Q_OXI_SENDING_SOUND_ABOUT)),
            sound,
            cx,
        );
        let mut rows = vec![self.setting_spot(&["oxi.send_silent"], sound, cx)];
        rows.extend(ROWS.iter().map(|row| {
            let set = row.set;
            let id = row.ids.first().copied().unwrap_or_default();
            let switch = switch_row(
                id,
                tr(row.title),
                Some(tr(row.about)),
                (row.get)(&prefs),
                cx.listener(move |this, &on: &bool, _, cx| {
                    this.set_sending_prefs(cx, |prefs| set(prefs, on));
                }),
                cx,
            );
            self.setting_spot(row.ids, switch, cx)
        }));
        rows
    }
}
