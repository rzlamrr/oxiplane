//! One wheel sequence replayed over the open chat at a fixed input rate.
#![deny(clippy::indexing_slicing)]

use super::navigation::on_screen;
use super::{pause, setting, wheel};
use crate::ui::app::OxiApp;
use gpui_kit::*;
use oxi::clock::Instant;
use serde_json::json;
use std::collections::HashSet;
use std::time::Duration;

/// Points a second, whatever the input rate.
const SPEED: f32 = 1800.;
/// Seconds before the direction turns.
const TURN: u64 = 10;

pub(super) fn start(_: &mut OxiApp, window: &mut Window, cx: &mut Context<OxiApp>) {
    super::run(window, cx, async |app, trace, cx| {
        let rate = setting("OXI_PERF_RATE", 60).clamp(1, 1000);
        let seconds = setting("OXI_PERF_SECONDS", 60);
        let step = SPEED / rate as f32;
        let mut rows = HashSet::new();
        trace.mark("measure");
        let started = Instant::now();
        let mut late = 0_u64;
        for tick in 0..rate * seconds {
            // Each event has its own time, so a slow frame does not stretch
            // the sequence.
            let due = Duration::from_micros(tick * 1_000_000 / rate);
            match due.checked_sub(started.elapsed()) {
                Some(wait) => pause(cx, wait).await,
                None => late += 1,
            }
            let up = (tick / (rate * TURN)).is_multiple_of(2);
            wheel(cx, if up { step } else { -step })?;
            if tick.is_multiple_of(rate / 4 + 1) {
                rows.extend(on_screen(app, cx)?);
            }
        }
        trace.mark("measured");
        trace.line(json!({
            "kind": "scroll", "events": rate * seconds, "rate": rate,
            "late_events": late, "rows": rows.len(),
        }));
        Some(())
    });
}
