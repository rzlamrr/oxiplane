//! An untouched window: in front, behind another one, and in the tray. The
//! harness reads the process from outside between the marks.
#![deny(clippy::indexing_slicing)]

use super::{pause, setting};
use crate::ui::app::OxiApp;
use gpui_kit::*;
use std::time::Duration;

pub(super) fn start(_: &mut OxiApp, window: &mut Window, cx: &mut Context<OxiApp>) {
    super::run(window, cx, async |_, trace, cx| {
        let settle = Duration::from_secs(setting("OXI_PERF_SETTLE", 30));
        let observe = Duration::from_secs(setting("OXI_PERF_SECONDS", 120));
        for phase in ["foreground", "background", "tray"] {
            match phase {
                "background" => cover(cx).await?,
                "tray" => cx.update(crate::ui::link_inbox::hide_main_window).ok()?,
                _ => {}
            }
            pause(cx, settle).await;
            trace.mark(phase);
            pause(cx, observe).await;
            trace.mark("observed");
        }
        Some(())
    });
}

/// Another window of this process takes the focus.
async fn cover(cx: &mut AsyncWindowContext) -> super::Outcome {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(40.), px(40.)),
            size: size(px(200.), px(120.)),
        })),
        ..Default::default()
    };
    let opened = cx.update(|_, cx| {
        cx.open_window(options, |window, cx| {
            let blank = cx.new(|_| EmptyView);
            cx.new(|cx| gpui_kit::component::Root::new(blank, window, cx))
        })
    });
    let other = opened.ok()?.await.ok()?;
    cx.update(|_, cx| other.update(cx, |_, window, _| window.activate_window()))
        .ok()?
        .ok()
}
