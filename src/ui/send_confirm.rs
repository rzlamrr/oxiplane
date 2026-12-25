//! "Send this sticker?": the Oxi option to ask before a
//! sticker, a GIF, a voice message or a round video goes to the chat
//! (`stickerConfirmation`, `gifConfirmation`, `voiceConfirmation`,
//! `roundConfirmation`).
//!
//! A picked sticker or GIF waits in the chat it was picked for
//! (`ChatUi::send_ask`), so another chat never sends it. A recording holds
//! its question itself (`RecordingUi::ask_send`): a voice message is paused
//! meanwhile, and Cancel keeps the recording.
#![deny(clippy::indexing_slicing)]

use super::app::QuillApp;
use super::recording_state::CaptureFor;
use super::shell::{DialogKind, QuillShell};
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::*;
use quill::ids::FileId;
use quill::lang::{Key, keys, tr};

/// tdesktop `boxWidth`.
const BOX_WIDTH: f32 = 380.;

/// A sticker chosen for the open chat.
pub(super) struct StickerPick {
    pub(super) file_id: FileId,
    pub(super) emoji: String,
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) thumb: Option<(FileId, i32, i32)>,
}

/// A GIF chosen for the open chat.
pub(super) struct GifPick {
    pub(super) file_id: FileId,
    pub(super) duration: i32,
    pub(super) width: i32,
    pub(super) height: i32,
}

/// What waits for "Send".
pub(super) enum SendAsk {
    Sticker(StickerPick),
    Gif(GifPick),
}

type Answer = fn(&mut QuillApp, &mut Window, &mut Context<QuillApp>);

impl QuillApp {
    pub(super) fn ask_before_send(&mut self, ask: SendAsk, cx: &mut Context<Self>) {
        self.chat_ui.send_ask = Some(ask);
        cx.notify();
    }

    fn drop_send_ask(&mut self, cx: &mut Context<Self>) {
        self.chat_ui.send_ask = None;
        cx.notify();
    }

    fn confirm_send_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.chat_ui.send_ask.take() {
            Some(SendAsk::Sticker(pick)) => {
                // As `send_sticker_cell`: a suggested sticker takes the
                // place of the emoji that suggested it.
                let suggested = self.suggestion_rows_shown(cx);
                // Nothing flies: the pressed cell is behind the box.
                super::send_fly::forget_source();
                if self.send_sticker_now(pick, cx) && suggested {
                    self.clear_suggested_emoji(window, cx);
                }
            }
            Some(SendAsk::Gif(pick)) => self.send_gif_now(pick, cx),
            None => {}
        }
        cx.notify();
    }

    /// Whether the recording of the window in place waits for "Send"
    /// instead of going out now.
    pub(super) fn hold_recording_send(&mut self, cx: &mut Context<Self>) -> bool {
        if self.recording.purpose() != Some(CaptureFor::Message) {
            return false;
        }
        let options = quill::oxi::options::current();
        let asks = if self.recording.video().is_some() {
            options.round_confirmation
        } else {
            options.voice_confirmation
        };
        if !asks {
            return false;
        }
        if self
            .recording
            .voice()
            .is_some_and(|voice| !voice.is_paused())
        {
            self.toggle_record_pause(cx);
        }
        self.recording.ask_send();
        let waits = self.ask_waits();
        let asker = self.windows.scope;
        self.windows
            .open_box_in(DialogKind::SendRecording, asker, waits);
        cx.notify();
        true
    }

    /// Cancel keeps the recording. A round video already at its limit has
    /// nothing left to record: it is discarded or kept from the record bar.
    fn drop_recording_ask(&mut self, cx: &mut Context<Self>) {
        if !self.recording.send_confirming() {
            return;
        }
        self.recording.end_question();
        if self
            .recording
            .video()
            .is_some_and(|video| video.time_left().is_zero())
        {
            self.recording.ask_discard(None);
        }
        cx.notify();
    }

    fn confirm_recording_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.recording.send_confirming() {
            return;
        }
        self.recording.end_question();
        if let Some(origin) = self.recording.origin() {
            self.in_window_scope(origin, cx, |app, cx| app.send_recording_here(window, cx));
        }
        cx.notify();
    }

    fn build_send_pick_dialog(
        app: &Entity<QuillApp>,
        shell: &Entity<QuillShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let text = match app.read(cx).chat_ui.send_ask {
            Some(SendAsk::Gif(_)) => keys::Q_OXI_CONFIRM_GIF,
            _ => keys::Q_OXI_CONFIRM_STICKER,
        };
        send_box(
            app,
            shell,
            dialog,
            DialogKind::SendPick,
            text,
            |app, _, cx| app.drop_send_ask(cx),
            Self::confirm_send_ask,
            cx,
        )
    }

    fn build_send_recording_dialog(
        app: &Entity<QuillApp>,
        shell: &Entity<QuillShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let text = if app.read(cx).recording.video().is_some() {
            keys::Q_OXI_CONFIRM_ROUND
        } else {
            keys::Q_OXI_CONFIRM_VOICE
        };
        send_box(
            app,
            shell,
            dialog,
            DialogKind::SendRecording,
            text,
            |app, _, cx| app.drop_recording_ask(cx),
            Self::confirm_recording_ask,
            cx,
        )
    }
}

/// The question with Cancel and Send; Enter sends, Escape cancels.
#[allow(clippy::too_many_arguments)]
fn send_box(
    app: &Entity<QuillApp>,
    shell: &Entity<QuillShell>,
    dialog: Dialog,
    kind: DialogKind,
    text: Key,
    cancel: Answer,
    send: Answer,
    cx: &mut App,
) -> Dialog {
    let on_close = QuillShell::on_close_kind(app, shell, kind, cancel);
    let footer = app.update(cx, |_, cx| {
        // Send comes first, on the right: the box focuses its first control,
        // and Enter presses it.
        div()
            .flex()
            .flex_row_reverse()
            .gap_2()
            .child(
                Button::new("send-ask-ok")
                    .label(tr(keys::SEND_BUTTON))
                    .primary()
                    .on_click(cx.listener(move |this, _, window, cx| send(this, window, cx))),
            )
            .child(
                Button::new("send-ask-cancel")
                    .label(tr(keys::CANCEL))
                    .ghost()
                    .on_click(cx.listener(move |this, _, window, cx| cancel(this, window, cx))),
            )
    });
    let ok_app = app.clone();
    dialog
        .overlay(true)
        .w(px(BOX_WIDTH))
        // Returning false leaves the closing to the shell, so `on_close`
        // (which cancels) never runs after Send.
        .on_ok(move |_, window, cx| {
            ok_app.update(cx, |app, cx| send(app, window, cx));
            false
        })
        .content(move |content, _, _| content.child(div().text_sm().child(tr(text))))
        .footer(footer)
        .on_close(on_close)
}

crate::ui::shell::register_dialogs! {
    /// "Send this sticker?" (or GIF).
    SendPick => DialogSpec::new(
        2942,
        |app| app.chat_ui.send_ask.is_some(),
        QuillApp::build_send_pick_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.drop_send_ask(cx)),
    /// "Send this voice message?" (or round video).
    SendRecording => DialogSpec::new(
        91,
        |app| app.recording.send_confirming(),
        QuillApp::build_send_recording_dialog,
    )
    .close(|app, _, cx| app.drop_recording_ask(cx)),
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "send_confirm_tests.rs"]
mod tests;
