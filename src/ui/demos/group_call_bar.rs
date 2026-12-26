//! Screenshot demo: the main window's bar for a joined voice chat, for the
//! tooltips of its icon-only mute and leave buttons (hover with
//! `OXI_DEMO_CLICK=m:x,y`; injected, no live Telegram, no call).
#![deny(clippy::indexing_slicing)]

use crate::ui::app::OxiApp;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use oxi::state::ActiveGroupCall;

register_demos![
    DemoSpec::chats(
        "ready-group-call-bar",
        "screenshot demo — joined voice chat bar in the main window"
    )
    .setup(OxiApp::demo_group_call_bar)
];

impl OxiApp {
    fn demo_group_call_bar(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let manager = std::env::var_os("OXI_DEMO_MANAGER").is_some();
        let leave_box = std::env::var_os("OXI_DEMO_GROUP_CALL_LEAVE").is_some();
        if let Some(session) = self.demo_session.as_mut() {
            session.calls.active_group_call = Some(ActiveGroupCall {
                is_joined: true,
                is_video_chat: true,
                can_be_managed: manager || leave_box,
                participant_count: 12,
                title: "Weekly sync".into(),
                ..ActiveGroupCall::fresh(4401)
            });
        }
        if leave_box {
            self.open_group_call_end_dialog(cx);
        }
        cx.notify();
    }
}
