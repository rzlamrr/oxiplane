//! Switching between cached chats with the keyboard, in a fixed order.
#![deny(clippy::indexing_slicing)]

use super::fixture::{CHATS, DRAFT_CHAT, DRAFT_TEXT, SCROLLED_CHAT, chat_id};
use super::trace::Trace;
use super::{Outcome, next_frame, pause, send, setting, wheel};
use crate::ui::app::OxiApp;
use gpui_kit::*;
use oxi::clock::Instant;
use oxi::ids::MessageId;
use serde_json::json;
use std::time::Duration;

#[cfg(target_os = "macos")]
pub(super) const NEXT: &str = "cmd-pagedown";
#[cfg(target_os = "macos")]
pub(super) const PREVIOUS: &str = "cmd-pageup";
#[cfg(not(target_os = "macos"))]
pub(super) const NEXT: &str = "ctrl-pagedown";
#[cfg(not(target_os = "macos"))]
pub(super) const PREVIOUS: &str = "ctrl-pageup";

/// Frames to wait for the chat before the switch counts as failed.
const MAX_FRAMES: u32 = 120;

pub(super) fn start(_: &mut OxiApp, window: &mut Window, cx: &mut Context<OxiApp>) {
    super::run(window, cx, async |app, trace, cx| {
        // Down the list and back up is one lap, 38 switches. The first
        // fills the caches and is reported apart.
        let laps = setting("OXI_PERF_LAPS", 6);
        let mut latest = None;
        trace.mark("warm");
        lap(app, trace, cx, &mut latest).await?;
        trace.mark("measure");
        for _ in 0..laps {
            lap(app, trace, cx, &mut latest).await?;
        }
        Some(())
    });
}

async fn lap(
    app: &WeakEntity<OxiApp>,
    trace: &mut Trace,
    cx: &mut AsyncWindowContext,
    latest: &mut Option<Vec<MessageId>>,
) -> Outcome {
    for target in 1..CHATS {
        switch(app, trace, cx, NEXT, target, latest).await?;
    }
    for target in (0..CHATS - 1).rev() {
        switch(app, trace, cx, PREVIOUS, target, latest).await?;
    }
    Some(())
}

/// Presses the next or previous chat shortcut and follows the frames until
/// one has painted `target`'s messages.
async fn switch(
    app: &WeakEntity<OxiApp>,
    trace: &mut Trace,
    cx: &mut AsyncWindowContext,
    key: &'static str,
    target: usize,
    latest: &mut Option<Vec<MessageId>>,
) -> Outcome {
    trace.drain();
    let input = Instant::now();
    press(cx, key)?;
    let mut stale = 0;
    let mut presented = None;
    for _ in 0..MAX_FRAMES {
        next_frame(cx).await?;
        let shown = trace.drain();
        if painted(app, cx, target)? {
            // A frame that repainted nothing new is not the one looked for.
            if shown.is_some() {
                presented = shown;
                break;
            }
        } else if shown.is_some() {
            stale += 1;
        }
    }
    // Time for late rows to settle, as between two
    // presses of a person holding the key.
    pause(cx, Duration::from_millis(80)).await;
    let draft = (target == DRAFT_CHAT).then(|| {
        app.read_with(cx, |app, cx| app.composer.read(cx).value() == DRAFT_TEXT)
            .unwrap_or(false)
    });
    let mut position = None;
    if target == SCROLLED_CHAT {
        // The app opens a chat from the list at its latest messages, also
        // one that was left scrolled up.
        let rows = on_screen(app, cx)?;
        position = Some(*latest.get_or_insert_with(|| rows.clone()) == rows);
        for _ in 0..10 {
            wheel(cx, 120.)?;
            next_frame(cx).await?;
        }
        pause(cx, Duration::from_millis(400)).await;
    }
    let input = trace.micros(input);
    trace.line(json!({
        "kind": "switch", "chat": target, "input": input, "presented": presented,
        "stale_frames": stale, "draft_kept": draft, "place_right": position,
    }));
    Some(())
}

pub(super) fn press(cx: &mut AsyncWindowContext, key: &'static str) -> Outcome {
    let keystroke = Keystroke::parse(key).ok()?;
    send(
        cx,
        PlatformInput::KeyDown(KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: false,
        }),
    )
}

/// Whether the last frame painted `target`'s messages.
fn painted(app: &WeakEntity<OxiApp>, cx: &mut AsyncWindowContext, target: usize) -> Option<bool> {
    app.read_with(cx, |app, _| {
        app.history.seen.try_borrow().is_ok_and(|seen| {
            seen.as_ref()
                .is_some_and(|seen| seen.chat == chat_id(target) && !seen.ids.is_empty())
        })
    })
    .ok()
}

pub(super) fn on_screen(
    app: &WeakEntity<OxiApp>,
    cx: &mut AsyncWindowContext,
) -> Option<Vec<MessageId>> {
    app.read_with(cx, |app, _| {
        app.history
            .on_screen
            .try_borrow()
            .map(|rows| rows.clone())
            .ok()
    })
    .ok()?
}
