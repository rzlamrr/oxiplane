//! Screenshot demo for message filters (`oxi_filters`).
#![deny(clippy::indexing_slicing)]

use super::app::QuillApp;
use gpui_kit::*;
use quill::ids::ChatId;
use quill::oxi::filters::RegexFilter;
use quill::settings_catalog::Page;

impl QuillApp {
    /// Demo: chat 11 with two filters: `QUILL_DEMO_FILTERS=list` its filter
    /// box, `settings` the page in Settings, anything else the chat.
    fn demo_ready_message_filters(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let chat = ChatId(11);
        self.change_message_filters(cx, |rules| {
            rules.enabled = true;
            rules.enabled_in_chats = true;
            rules.put(RegexFilter::new("(?i)hello|waiting", None));
            rules.put(RegexFilter::new("(?i)casino|airdrop", None));
        });
        match std::env::var("QUILL_DEMO_FILTERS").as_deref() {
            Ok("list") => self.open_message_filters(Some(chat), cx),
            Ok("settings") => self.open_settings(Some(Page::Oxi), cx),
            _ => {}
        }
    }
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chats(
        "ready-message-filters",
        "screenshot demo — message filters"
    )
    .setup(QuillApp::demo_ready_message_filters),
];
