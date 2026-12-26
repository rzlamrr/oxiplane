//! `ready-agent-connected`: the connected strip over the ready chat list.
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use gpui_kit::*;
use oxi::agent::access;

/// `ready-agent-connected`: the strip with one agent connected, or two with
/// `OXI_DEMO_AGENT=two`.
fn demo_connected(_: &mut OxiApp, _: &mut Window, _: &mut Context<OxiApp>) {
    oxi::fast_buttons::set_persistence(false);
    access::set_enabled(true);
    let two = std::env::var("OXI_DEMO_AGENT").is_ok_and(|mode| mode == "two");
    let mut names = vec!["Claude Code"];
    if two {
        names.push("Cursor");
    }
    let guards: Vec<_> = names
        .into_iter()
        .map(oxi::agent::activity::connect)
        .collect();
    // The demo window lives until the process ends.
    std::mem::forget(guards);
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-agent-connected").setup(demo_connected),
];
