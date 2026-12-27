//! QUILL: the first graphics session, created on a worker
//! (docs/decisions/launch-graphics-workers.md). Loading the display driver
//! and creating the D3D11 device is one of the longest waits of a launch,
//! and nothing before the first window needs its result.

use std::sync::{Mutex, PoisonError};
use std::thread::JoinHandle;

use anyhow::Result;

use crate::graphics::GraphicsSession;

/// The worker making the first graphics session, until the platform takes it.
static FIRST: Mutex<Option<JoinHandle<Result<GraphicsSession>>>> = Mutex::new(None);

pub(crate) fn direct_composition_disabled() -> bool {
    std::env::var("GPUI_DISABLE_DIRECT_COMPOSITION")
        .is_ok_and(|value| value == "true" || value == "1")
}

/// Starts creating the graphics session the platform will attach to when it
/// runs.
pub(crate) fn prepare_graphics() {
    let mut first = FIRST.lock().unwrap_or_else(PoisonError::into_inner);
    if first.is_none() {
        *first = std::thread::Builder::new()
            .name("gpui-prepare-gpu".into())
            .spawn(|| {
                // Read by the first window; kept for the process.
                crate::system_font_rendering_params();
                GraphicsSession::new(direct_composition_disabled())
            })
            .ok();
    }
}

/// The prepared session, waiting for it if it is still being made. `None` when
/// there is none or it failed: the caller creates one, and reports why it
/// can't.
pub(crate) fn take_graphics() -> Option<GraphicsSession> {
    let worker = FIRST
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()?;
    match worker.join() {
        Ok(Ok(graphics)) => Some(graphics),
        Ok(Err(error)) => {
            log::warn!("preparing DirectX failed, trying again: {error:#}");
            None
        }
        Err(_) => None,
    }
}
