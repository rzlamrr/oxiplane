//! Screenshot demo for message filters (`oxi_filters`).
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use gpui_kit::*;
use oxi::ids::ChatId;
use oxi::oxi::filters::RegexFilter;
use oxi::settings_catalog::Page;

impl OxiApp {
    /// Demo: chat 11 with two filters: `OXI_DEMO_FILTERS=list` its filter
    /// box, `settings` the page in Settings, anything else the chat.
    fn demo_ready_message_filters(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let chat = ChatId(11);
        self.change_message_filters(cx, |rules| {
            rules.enabled = true;
            rules.enabled_in_chats = true;
            rules.put(RegexFilter::new("(?i)hello|waiting", None));
            rules.put(RegexFilter::new("(?i)casino|airdrop", None));
        });
        match std::env::var("OXI_DEMO_FILTERS").as_deref() {
            Ok("list") => self.open_message_filters(Some(chat), cx),
            Ok("settings") => self.open_settings_at(Page::Oxi, "oxi.filters", cx),
            _ => {}
        }
    }
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chats(
        "ready-message-filters",
        "screenshot demo — message filters"
    )
    .setup(OxiApp::demo_ready_message_filters),
];
