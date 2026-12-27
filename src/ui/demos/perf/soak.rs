//! The same round of pictures, stickers, search, chats and accounts, again
//! and again: what a round leaves behind shows as a rising line.
#![deny(clippy::indexing_slicing)]

use super::fixture::{self, chat_id};
use super::navigation::{NEXT, PREVIOUS, press};
use super::{Outcome, pause, setting};
use crate::ui::app::OxiApp;
use crate::ui::media_panel::PanelTab;
use gpui_kit::*;
use oxi::diagnostics::MemorySink;
use oxi::ids::MessageId;
use oxi::state::Session;
use std::sync::Arc;
use std::time::Duration;

const LOOK: Duration = Duration::from_millis(400);
/// Chats passed on the way down and back.
const CHATS: usize = 5;

pub(super) fn start(_: &mut OxiApp, window: &mut Window, cx: &mut Context<OxiApp>) {
    super::run(window, cx, async |app, trace, cx| {
        let cycles = setting("OXI_PERF_CYCLES", 30);
        let settle = Duration::from_secs(setting("OXI_PERF_SETTLE", 3));
        let mut other = Some(Box::new(fixture::soak(Arc::new(MemorySink::new()))));
        for number in 1..=cycles {
            gallery(app, cx, number).await?;
            stickers(app, cx).await?;
            search(app, cx).await?;
            for key in [NEXT, PREVIOUS] {
                for _ in 0..CHATS {
                    press(cx, key)?;
                    pause(cx, LOOK / 4).await;
                }
            }
            accounts(app, cx, &mut other).await?;
            pause(cx, settle).await;
            let tasks = cx.foreground_executor().live_tasks();
            trace.cycle(number, tasks.values().sum());
            // The harness reads the process now.
            pause(cx, Duration::from_secs(1)).await;
        }
        Some(())
    });
}

/// Four pictures of the open chat in the viewer, others each round.
async fn gallery(app: &WeakEntity<OxiApp>, cx: &mut AsyncWindowContext, round: u64) -> Outcome {
    let pictures = app
        .read_with(cx, |app, _| {
            let history = app.session()?.histories.get(&chat_id(0).0)?;
            let pictures: Vec<MessageId> = history
                .messages
                .values()
                .filter(|row| row.media_album_id != 0)
                .map(|row| row.id)
                .collect();
            Some(pictures)
        })
        .ok()??;
    let first = (round as usize * 4) % pictures.len().max(1);
    for picture in pictures.iter().cycle().skip(first).take(4) {
        app.update(cx, |app, cx| {
            app.open_media_viewer(chat_id(0), *picture, cx)
        })
        .ok()?;
        pause(cx, LOOK).await;
        app.update(cx, |app, cx| app.close_media_viewer(cx)).ok()?;
        pause(cx, LOOK / 4).await;
    }
    Some(())
}

async fn stickers(app: &WeakEntity<OxiApp>, cx: &mut AsyncWindowContext) -> Outcome {
    for tab in [PanelTab::Stickers, PanelTab::Emoji] {
        app.update(cx, |app, cx| app.open_media_panel(tab, cx))
            .ok()?;
        pause(cx, LOOK).await;
    }
    app.update(cx, |app, cx| app.close_media_panel(cx)).ok()?;
    Some(())
}

async fn search(app: &WeakEntity<OxiApp>, cx: &mut AsyncWindowContext) -> Outcome {
    app.update_in(cx, |app, window, cx| {
        app.open_global_search_for("Chat 1", window, cx)
    })
    .ok()?;
    pause(cx, LOOK).await;
    app.update_in(cx, |app, window, cx| app.close_search_ui(window, cx))
        .ok()?;
    pause(cx, LOOK / 4).await;
    Some(())
}

/// To the other account and back. A demo has no TDLib client, so this is the
/// screen's part of a switch: its surfaces end and another session shows.
async fn accounts(
    app: &WeakEntity<OxiApp>,
    cx: &mut AsyncWindowContext,
    other: &mut Option<Box<Session>>,
) -> Outcome {
    for _ in 0..2 {
        app.update_in(cx, |app, window, cx| {
            app.end_account_surfaces(window, cx);
            std::mem::swap(&mut app.demo_session, other);
            if let Some(session) = app.demo_session.as_mut() {
                session.open_chat(chat_id(0));
            }
            cx.notify();
        })
        .ok()?;
        pause(cx, LOOK).await;
    }
    Some(())
}
