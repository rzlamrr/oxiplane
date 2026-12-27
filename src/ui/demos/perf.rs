//! Performance scenarios (docs/performance.md): offline demos that send
//! themselves the same input every run and write what each frame cost.
//!
//! Only in `frame-profiler` builds, never in a release. `scripts/perf/trace.py`
//! starts them with `OXI_PERF_TRACE=<file>`, turns the file into a report and
//! says which runs are incomplete. A line of the trace is one JSON object;
//! times are microseconds since `clock.unix_us`. It holds indexes and
//! numbers only, never a title, a text or a path.
#![cfg(feature = "frame-profiler")]
#![deny(clippy::indexing_slicing)]

mod fixture;
mod idle;
mod navigation;
mod scrolling;
mod soak;
mod trace;

use crate::ui::app::OxiApp;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use std::time::Duration;
use trace::Trace;

const NOTE: &str = "performance scenario (synthetic chats, no live Telegram)";

register_demos![
    DemoSpec::ready("perf-navigation", fixture::chats, NOTE).setup(navigation::start),
    DemoSpec::ready("perf-scroll-text", fixture::text, NOTE).setup(scrolling::start),
    DemoSpec::ready("perf-scroll-albums", fixture::albums, NOTE).setup(scrolling::start),
    DemoSpec::ready("perf-scroll-emoji", fixture::emoji, NOTE).setup(scrolling::start),
    DemoSpec::ready("perf-scroll-animated", fixture::animated, NOTE).setup(scrolling::start),
    DemoSpec::ready("perf-idle", fixture::chats, NOTE).setup(idle::start),
    DemoSpec::ready("perf-soak", fixture::soak, NOTE).setup(soak::start),
];

/// The running scenario, owned by the app until it quits.
struct Scenario(#[allow(dead_code, reason = "held so the scenario is not dropped")] Task<()>);

impl Global for Scenario {}

/// Runs `scenario` once the window has settled, then quits the app. Without
/// `OXI_PERF_TRACE` the demo only shows its chats.
fn run<F>(window: &mut Window, cx: &mut Context<OxiApp>, scenario: F)
where
    F: AsyncFnOnce(&WeakEntity<OxiApp>, &mut Trace, &mut AsyncWindowContext) -> Outcome + 'static,
{
    let Some(path) = std::env::var_os("OXI_PERF_TRACE").filter(|path| !path.is_empty()) else {
        return;
    };
    // screen-scope: the scenario drives the one demo session, which never switches accounts.
    let task = cx.spawn_in(window, async move |app, cx| {
        let Some(mut trace) = Trace::create(path.as_ref()) else {
            eprintln!("oxi perf: the trace file could not be created");
            let _ = cx.update(|_, cx| cx.quit());
            return;
        };
        pause(cx, Duration::from_secs(2)).await;
        // The end line is what makes a trace complete: a window that went
        // away, or a trace that could not be written, leaves none.
        if scenario(&app, &mut trace, cx).await.is_some() {
            trace.end();
        }
        let _ = cx.update(|_, cx| cx.quit());
    });
    cx.set_global(Scenario(task));
}

/// `None`: the window or the app went away mid-scenario.
type Outcome = Option<()>;

async fn pause(cx: &AsyncWindowContext, time: Duration) {
    cx.background_executor().timer(time).await;
}

/// Waits until the frame drawn next is on its way to the screen.
async fn next_frame(cx: &mut AsyncWindowContext) -> Outcome {
    let (shown, wait) = futures_channel::oneshot::channel();
    cx.update(|window, _| {
        window.on_next_frame(move |_, _| {
            let _ = shown.send(());
        });
    })
    .ok()?;
    wait.await.ok()
}

fn send(cx: &mut AsyncWindowContext, event: PlatformInput) -> Outcome {
    cx.update(|window, cx| {
        window.dispatch_event(event, cx);
    })
    .ok()
}

fn wheel(cx: &mut AsyncWindowContext, dy: f32) -> Outcome {
    send(
        cx,
        PlatformInput::Scroll(ScrollEvent {
            position: point(px(800.), px(350.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        }),
    )
}

/// A whole number from the environment, or `default`.
fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(default)
}
