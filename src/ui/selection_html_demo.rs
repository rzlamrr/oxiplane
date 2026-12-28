//! Screenshot demo for "Save as HTML" (`parity:menu-save-selection-html`):
//! a chat with a rich message selected, so the selection bar offers the
//! action (injected, no live Telegram).
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use super::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use oxi::composer::ForwardDraft;
use oxi::ids::{ChatId, MessageId};
use serde_json::{Value, json};
use std::sync::atomic::Ordering;

register_demos![
    DemoSpec::chats(
        "ready-save-html",
        "screenshot demo — a selected rich message offers Save as HTML (injected)"
    )
    .setup(OxiApp::demo_save_html),
    DemoSpec::chats(
        "ready-rich-media",
        "screenshot demo - expandable rich message with inline photo (injected)"
    )
    .setup(OxiApp::demo_rich_media),
];

pub(super) const CHAT: ChatId = ChatId(41);
pub(super) const RICH: MessageId = MessageId(401);
pub(super) const TEXT: MessageId = MessageId(402);

fn plain(text: &str) -> Value {
    json!({"@type": "richTextPlain", "text": text})
}

/// The rich message: a heading, styled text, a checklist, spoilers in two
/// items, a quote, details and a table.
pub(super) fn rich_blocks() -> Value {
    json!([
        {"@type": "pageBlockSectionHeading", "size": 1, "text": plain("Weekend trip")},
        {"@type": "pageBlockParagraph", "text": {"@type": "richTexts", "texts": [
            plain("Train leaves at "),
            {"@type": "richTextBold", "text": plain("8:40")},
            plain(" from platform "),
            {"@type": "richTextFixed", "text": plain("3B")},
            plain(". Tickets are on the "),
            {"@type": "richTextUrl", "text": plain("booking page"),
                "url": "https://example.com/booking", "is_cached": false},
            plain("."),
        ]}},
        {"@type": "pageBlockList", "items": [
            {"@type": "pageBlockListItem", "label": "•", "has_checkbox": true, "is_checked": true,
                "value": 0, "type": "",
                "blocks": [{"@type": "pageBlockParagraph", "text": plain("Book the cabin")}]},
            {"@type": "pageBlockListItem", "label": "•", "has_checkbox": true, "is_checked": false,
                "value": 0, "type": "",
                "blocks": [{"@type": "pageBlockParagraph", "text": {"@type": "richTexts", "texts": [
                    plain("Pack the "),
                    {"@type": "richTextBold", "text": plain("tent")},
                ]}}]},
        ]},
        {"@type": "pageBlockList", "items": [
            {"@type": "pageBlockListItem", "label": "•", "has_checkbox": false, "is_checked": false,
                "value": 0, "type": "",
                "blocks": [{"@type": "pageBlockParagraph", "text": {"@type": "richTextSpoiler",
                    "text": plain("Secret stop")}}]},
            {"@type": "pageBlockListItem", "label": "•", "has_checkbox": false, "is_checked": false,
                "value": 0, "type": "",
                "blocks": [{"@type": "pageBlockParagraph", "text": {"@type": "richTextSpoiler",
                    "text": plain("Second secret")}}]},
        ]},
        {"@type": "pageBlockBlockQuote", "credit": plain(""), "blocks": [
            {"@type": "pageBlockParagraph", "text": {"@type": "richTexts", "texts": [
                plain("Bring a "),
                {"@type": "richTextItalic", "text": plain("warm")},
                plain(" jacket"),
            ]}},
        ]},
        {"@type": "pageBlockDetails", "is_open": true,
            "header": {"@type": "richTexts", "texts": [
                plain("Packing "),
                {"@type": "richTextBold", "text": plain("list")},
            ]},
            "blocks": [{"@type": "pageBlockParagraph", "text": {"@type": "richTexts", "texts": [
                plain("Boots, "),
                {"@type": "richTextBold", "text": plain("rope")},
                plain(" and a map"),
            ]}}]},
        {"@type": "pageBlockTable", "caption": plain(""), "is_bordered": true,
            "is_striped": false, "is_compact": false, "cells": [
            [{"@type": "pageBlockTableCell", "text": plain("Day"), "is_header": true,
                "colspan": 1, "rowspan": 1},
             {"@type": "pageBlockTableCell", "text": plain("Plan"), "is_header": true,
                "colspan": 1, "rowspan": 1}],
            [{"@type": "pageBlockTableCell", "text": plain("Sat"), "is_header": false,
                "colspan": 1, "rowspan": 1},
             {"@type": "pageBlockTableCell", "text": plain("Lake loop"), "is_header": false,
                "colspan": 1, "rowspan": 1}],
        ]},
    ])
}

impl OxiApp {
    fn demo_rich_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_save_html(window, cx);
        self.share.forward = crate::ui::forward_stage::ForwardStage::None;
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let photo = super::demo::demo_file_json(9042, &super::demo::demo_thumb_png_path(), true);
        let Ok(photo) = serde_json::from_str::<Value>(&photo) else {
            return;
        };
        use base64::Engine as _;
        let mini = std::fs::read(super::demo::demo_thumb_png_path())
            .ok()
            .map(|bytes| base64::engine::general_purpose::STANDARD.encode(bytes))
            .unwrap_or_default();
        let screenshots: Vec<_> = (0..10)
            .filter_map(|index| {
                let path = if index % 3 == 0 {
                    super::demo::demo_thumb_png_path()
                } else {
                    String::new()
                };
                let file = super::demo::demo_file_json(9050 + index, &path, index % 3 == 0);
                let file = serde_json::from_str::<Value>(&file).ok()?;
                Some(
                    json!({"@type": "pageBlockPhoto", "photo": {"@type": "photo", "sizes": [
                {"type": "m", "width": 320, "height": 480, "photo": file}],
                "minithumbnail": {"@type": "minithumbnail", "width": 32, "height": 32, "data": mini}}, "has_spoiler": false}),
                )
            })
            .collect();
        // Allow a capture of the contents independently of scripted input.
        let open = std::env::var_os("OXI_DEMO_RICH_OPEN").is_some();
        let content = json!({"@type": "messageRichMessage", "message": {
            "@type": "richMessage", "is_full": true, "blocks": [
                {"@type": "pageBlockSectionHeading", "size": 1, "text": plain("Rich media")},
                {"@type": "pageBlockParagraph", "text": {"@type": "richTextIcon", "width": 320, "height": 180,
                        "document": {"@type": "document", "mime_type": "image/png", "document": photo}}},
                {"@type": "pageBlockDetails", "is_open": open, "header": plain("Screenshots"), "blocks": [
                    {"@type": "pageBlockCollage", "blocks": screenshots}
                ]},
                {"@type": "pageBlockParagraph", "text": plain("Always visible")}
            ]
        }});
        let update = json!({"@type": "updateMessageContent", "chat_id": CHAT.0, "message_id": RICH.0, "new_content": content});
        let sink: std::sync::Arc<dyn oxi::diagnostics::DiagnosticSink> = self.demo_ui.sink.clone();
        if let Some(owned) =
            oxi::telegram::client::copy_and_parse(&update.to_string(), &self.demo_ui.seq, &sink)
        {
            session.apply(owned);
        }
        self.sync_chat_ui(cx);
        if std::env::var_os("OXI_DEMO_RICH_VIEWER").is_some() {
            self.open_rich_media(CHAT, RICH, oxi::ids::FileId(9042), cx);
        }
    }

    fn demo_save_html(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
        let seq = &self.demo_ui.seq;
        let sink: std::sync::Arc<dyn oxi::diagnostics::DiagnosticSink> = self.demo_ui.sink.clone();
        let chat = CHAT.0;
        let updates = [
            json!({"@type": "updateNewChat", "chat": {"id": chat, "title": "Trip planning",
                "type": {"@type": "chatTypePrivate", "user_id": chat}, "unread_count": 0}}),
            json!({"@type": "updateChatPosition", "chat_id": chat, "position": {
                "@type": "chatPosition", "list": {"@type": "chatListMain"}, "order": "70",
                "is_pinned": false}}),
            json!({"@type": "updateNewMessage", "message": {"id": RICH.0, "chat_id": chat,
                "is_outgoing": false, "date": 1_790_631_720,
                "content": {"@type": "messageRichMessage", "message": {"@type": "richMessage",
                    "blocks": rich_blocks(), "is_rtl": false, "is_full": true}}}}),
            json!({"@type": "updateNewMessage", "message": {"id": TEXT.0, "chat_id": chat,
                "is_outgoing": true, "date": 1_790_631_780,
                "content": {"@type": "messageText", "text": {"@type": "formattedText",
                    "text": "Saving this one for later.", "entities": []}}}}),
        ];
        for update in updates {
            if let Some(owned) =
                oxi::telegram::client::copy_and_parse(&update.to_string(), seq, &sink)
            {
                session.apply(owned);
            }
        }
        session.open_chat(CHAT);
        self.share.forward = ForwardDraft::from_message(CHAT, oxi::ids::TopicId::None, RICH, false)
            .map_or(
                crate::ui::forward_stage::ForwardStage::None,
                crate::ui::forward_stage::ForwardStage::Selecting,
            );
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod tests {
    use super::{CHAT, RICH, TEXT};
    use crate::ui::app::OxiApp;
    use crate::ui::keybindings::bind_keys;
    use crate::ui::screenshot_demo::ScreenshotDemo;
    use crate::ui::shell::OxiShell;
    use gpui_kit::component::Root;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, Entity, Focusable, TestAppContext, VisualTestContext, px, size};
    use oxi::composer::ForwardDraft;

    const BUTTON: &str = "selection-save-html";
    /// The selection bar is showing (its Cancel button).
    const BAR: &str = "selection-cancel";

    fn new_app(cx: &mut TestAppContext) -> (Entity<OxiApp>, VisualTestContext) {
        cx.update(gpui_kit::init);
        cx.update(bind_keys);
        oxi::file_prefs::set_persistence(false);
        let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let slot_in = slot.clone();
        let handle = cx.open_window(size(px(1200.), px(860.)), move |window, cx| {
            let view = cx.new(|cx| {
                OxiApp::new_with_demo(
                    window,
                    cx,
                    None,
                    Some(ScreenshotDemo::named("ready-save-html")),
                )
            });
            *slot_in.borrow_mut() = Some(view.clone());
            let focus = view.focus_handle(cx);
            window.focus(&focus, cx);
            let shell = cx.new(|_| OxiShell::new(view));
            Root::new(shell, window, cx)
        });
        let app: Entity<OxiApp> = slot.borrow().clone().unwrap();
        let mut vcx = VisualTestContext::from_window(handle.into(), cx);
        frames(&mut vcx);
        (app, vcx)
    }

    /// Render the window (the selection bar snaps in a test).
    fn frames(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.update(|window, cx| window.render_frame(cx));
        }
        cx.run_until_parked();
    }

    fn has(cx: &mut VisualTestContext, id: &'static str) -> bool {
        cx.update(|window, _| window.try_find(id).is_some())
    }

    fn select(app: &Entity<OxiApp>, cx: &mut VisualTestContext, draft: Option<ForwardDraft>) {
        app.update(cx, |app, cx| {
            app.share.forward = draft.map_or(
                crate::ui::forward_stage::ForwardStage::None,
                crate::ui::forward_stage::ForwardStage::Selecting,
            );
            cx.notify();
        });
        frames(cx);
    }

    #[gpui_kit::test]
    fn the_bar_offers_save_as_html_for_one_selected_rich_message(cx: &mut TestAppContext) {
        let (app, mut cx) = new_app(cx);
        assert!(has(&mut cx, BAR));
        assert!(has(&mut cx, BUTTON));

        // Two messages selected: tdesktop offers it for a single item only.
        let mut both =
            ForwardDraft::from_message(CHAT, oxi::ids::TopicId::None, RICH, false).unwrap();
        both.toggle(CHAT, oxi::ids::TopicId::None, TEXT, false);
        select(&app, &mut cx, Some(both));
        assert!(has(&mut cx, BAR));
        assert!(!has(&mut cx, BUTTON));

        // A plain text message alone is not a rich message.
        select(
            &app,
            &mut cx,
            ForwardDraft::from_message(CHAT, oxi::ids::TopicId::None, TEXT, false),
        );
        assert!(!has(&mut cx, BUTTON));

        // Back to the rich message; the action ends the selection.
        select(
            &app,
            &mut cx,
            ForwardDraft::from_message(CHAT, oxi::ids::TopicId::None, RICH, false),
        );
        assert!(has(&mut cx, BUTTON));
        cx.update(|window, cx| window.click(BUTTON, cx));
        frames(&mut cx);
        assert!(app.read_with(&cx, |app, _| !app.share.forward.is_some()));
        assert!(!has(&mut cx, BUTTON));
    }

    #[gpui_kit::test]
    fn each_ending_gets_its_toast_and_only_an_ending_redraws(cx: &mut TestAppContext) {
        use oxi::rich_html::RichHtmlOutcome;
        let (app, mut cx) = new_app(cx);
        app.update(&mut cx, |app, _| {
            // Nothing ended (the demo has no live session): no redraw asked.
            assert!(!app.poll_rich_html_exports());

            // A picked folder is named as it is, never called "Downloads".
            let html = std::path::PathBuf::from("/Archive/Trip/Trip.html");
            app.toast_rich_html(&RichHtmlOutcome::Saved(html.clone()));
            let note = app.connection.note();
            assert_eq!(note.text(), "Message was saved to your Archive folder");
            assert_eq!(
                note.click(),
                &crate::ui::status_note::NoteClick::Reveal(html.clone())
            );

            app.toast_rich_html(&RichHtmlOutcome::Failed);
            let note = app.connection.note();
            assert_eq!(note.text(), "Could not save the message as HTML.");
            assert_eq!(note.click(), &crate::ui::status_note::NoteClick::Dismiss);

            // Logout or quit ends it silently.
            app.toast_rich_html(&RichHtmlOutcome::Cancelled);
            assert_eq!(
                app.connection.note().text(),
                "Could not save the message as HTML."
            );
        });
    }

    #[gpui_kit::test]
    fn protected_chats_never_offer_it(cx: &mut TestAppContext) {
        let (app, mut cx) = new_app(cx);
        app.update(&mut cx, |app, cx| {
            if let Some(session) = app.demo_session.as_mut() {
                let seq = std::sync::atomic::AtomicU64::new(session.last_seq + 1);
                let sink: std::sync::Arc<dyn oxi::diagnostics::DiagnosticSink> =
                    app.demo_ui.sink.clone();
                let json = format!(
                    r#"{{"@type":"updateChatHasProtectedContent","chat_id":{},"has_protected_content":true}}"#,
                    CHAT.0
                );
                if let Some(owned) = oxi::telegram::client::copy_and_parse(&json, &seq, &sink) {
                    session.apply(owned);
                }
            }
            cx.notify();
        });
        frames(&mut cx);
        assert!(has(&mut cx, BAR));
        assert!(!has(&mut cx, BUTTON));
    }
}
