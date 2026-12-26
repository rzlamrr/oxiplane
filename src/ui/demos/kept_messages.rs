//! `ready-kept-messages`: a group where three messages were deleted by
//! their senders and kept (injected, no live Telegram), for the chat's menu.
//! `OXI_DEMO_KEPT=box` opens the box that lists them.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::OxiApp;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use crate::ui::showcase_demo::{Scene, apply_ready_showcase};
use gpui_kit::*;
use std::sync::atomic::Ordering;

register_demos![
    DemoSpec::chats(
        "ready-kept-messages",
        "screenshot demo — deleted messages kept from a group"
    )
    .setup(OxiApp::demo_kept_messages),
];

impl OxiApp {
    fn demo_kept_messages(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            apply_ready_showcase(
                session,
                &self.demo_ui.sink,
                &self.demo_ui.seq,
                Scene::Hikers,
            );
        }
        // The user, whose own messages the menu offers to delete.
        self.demo_apply_jsons([r#"{"@type":"updateOption","name":"my_id","value":{"@type":"optionValueInteger","value":"100"}}"#.to_string()]);
        let ids = |app: &Self| {
            let session = app.session()?;
            let chat_id = session.open_chat_id()?;
            let theirs = session
                .shown_history(chat_id)?
                .values()
                .filter(|message| !message.is_outgoing)
                .map(|message| message.id.0.to_string());
            Some((chat_id.0, theirs.take(3).collect::<Vec<_>>().join(",")))
        };
        if let Some((chat_id, ids)) = ids(self) {
            self.demo_apply_jsons([format!(
                r#"{{"@type":"updateDeleteMessages","chat_id":{chat_id},"message_ids":[{ids}],"is_permanent":true,"from_cache":false}}"#
            )]);
        }
        if std::env::var("OXI_DEMO_KEPT").as_deref() == Ok("box") {
            self.open_kept_box(cx);
        }
        cx.notify();
    }
}
