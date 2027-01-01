#![cfg(test)]
#![cfg(feature = "demo-capture")]
//! Keys with no text field focused: into the message field with a chat
//! open, into the search otherwise (`stray_keys`).

use crate::ui::app::OxiApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::OxiShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, ClipboardItem, Entity, ExternalPaths, Focusable, TestAppContext, VisualTestContext,
    px, size,
};

#[cfg(target_os = "macos")]
const PASTE: &str = "cmd-v";
#[cfg(not(target_os = "macos"))]
const PASTE: &str = "ctrl-v";

fn frames(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    for _ in 0..3 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

fn open_demo(cx: &mut TestAppContext, demo: &str) -> (Entity<OxiApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let demo = ScreenshotDemo::named(demo);
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| OxiApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| OxiShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<OxiApp> = slot.borrow().clone().expect("app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    vcx.update(|window, _| window.activate_window());
    app.update(&mut vcx, |app, _| {
        app.main_window.handle = Some(handle.into())
    });
    frames(&mut vcx);
    (app, vcx)
}

fn blur(vcx: &mut VisualTestContext) {
    vcx.update(|window, cx| window.blur(cx));
    frames(vcx);
}

fn press(vcx: &mut VisualTestContext, keys: &str) {
    vcx.simulate_keystrokes(keys);
    frames(vcx);
}

fn composer(app: &Entity<OxiApp>, vcx: &mut VisualTestContext) -> (String, bool) {
    app.update_in(vcx, |app, window, cx| {
        let input = app.composer.read(cx);
        (
            input.value().to_string(),
            input.focus_handle(cx).is_focused(window),
        )
    })
}

fn search(app: &Entity<OxiApp>, vcx: &mut VisualTestContext) -> (String, bool) {
    app.update_in(vcx, |app, window, cx| {
        let input = app.search_ui.input.read(cx);
        (
            input.value().to_string(),
            input.focus_handle(cx).is_focused(window),
        )
    })
}

fn close_chat(app: &Entity<OxiApp>, vcx: &mut VisualTestContext) {
    app.update_in(vcx, |app, window, cx| app.back_to_chat_list(window, cx));
    frames(vcx);
}

/// A file on disk, as Explorer puts it on the clipboard.
fn copied_file(vcx: &mut VisualTestContext) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    vcx.write_to_clipboard(ClipboardItem {
        entries: vec![gpui_kit::ClipboardEntry::ExternalPaths(ExternalPaths(
            vec![path].into(),
        ))],
    });
}

#[gpui_kit::test]
fn typing_with_no_chat_open_starts_a_search(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_demo(cx, "ready-chats");
    let vcx = &mut vcx;
    close_chat(&app, vcx);
    blur(vcx);
    press(vcx, "r o s");
    assert_eq!(search(&app, vcx), ("ros".into(), true));
    app.read_with(vcx, |app, _| {
        assert!(app.search_is_open());
        let query = app.session().map(|s| s.search.search.query.clone());
        assert_eq!(query.as_deref(), Some("ros"));
    });
    assert_eq!(composer(&app, vcx).0, "");
}

#[gpui_kit::test]
fn typing_in_the_chat_list_starts_a_search(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_demo(cx, "ready-chats-composer");
    let vcx = &mut vcx;
    let before = composer(&app, vcx).0;
    app.update_in(vcx, |app, window, cx| app.focus_chat_list(window, cx));
    frames(vcx);
    press(vcx, "a");
    assert_eq!(search(&app, vcx), ("a".into(), true));
    assert_eq!(composer(&app, vcx).0, before);
}

#[gpui_kit::test]
fn a_pasted_line_starts_a_search(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_demo(cx, "ready-chats");
    let vcx = &mut vcx;
    close_chat(&app, vcx);
    blur(vcx);
    vcx.write_to_clipboard(ClipboardItem::new_string("two\n words".into()));
    press(vcx, PASTE);
    assert_eq!(search(&app, vcx), ("two words".into(), true));
}

#[gpui_kit::test]
fn typing_with_a_chat_open_goes_to_the_message(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_demo(cx, "ready-chats-composer");
    let vcx = &mut vcx;
    let before = composer(&app, vcx).0;
    for history in [false, true] {
        blur(vcx);
        if history {
            app.update_in(vcx, |app, window, cx| {
                window.focus(&app.message_ui.history_focus, cx)
            });
            frames(vcx);
        }
        assert!(!composer(&app, vcx).1);
        press(vcx, "h");
        assert!(composer(&app, vcx).1);
    }
    assert_eq!(composer(&app, vcx).0.len(), before.len() + 2);
    assert_eq!(search(&app, vcx).0, "");
}

#[gpui_kit::test]
fn a_pasted_file_is_attached_without_a_click_in_the_field(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_demo(cx, "ready-chats-composer");
    let vcx = &mut vcx;
    let before = app.read_with(vcx, |app, _| app.pending_attachments().len());
    app.update_in(vcx, |app, window, cx| {
        window.focus(&app.message_ui.history_focus, cx)
    });
    frames(vcx);
    copied_file(vcx);
    press(vcx, PASTE);
    let files = app.read_with(vcx, |app, _| app.pending_attachments().len());
    assert_eq!(files, before + 1);
}

#[gpui_kit::test]
fn pasted_text_goes_to_the_message(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_demo(cx, "ready-chats-composer");
    let vcx = &mut vcx;
    let before = composer(&app, vcx).0;
    blur(vcx);
    vcx.write_to_clipboard(ClipboardItem::new_string("pasted".into()));
    press(vcx, PASTE);
    let (text, focused) = composer(&app, vcx);
    assert!(focused);
    assert_eq!(text.replace("pasted", ""), before);
    assert_ne!(text, before);
}

#[gpui_kit::test]
fn settings_keep_their_keys(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_demo(cx, "ready-chats");
    let vcx = &mut vcx;
    close_chat(&app, vcx);
    app.update(vcx, |app, cx| app.open_settings(None, cx));
    frames(vcx);
    blur(vcx);
    press(vcx, "r");
    assert_eq!(search(&app, vcx).0, "");
    app.read_with(vcx, |app, _| assert!(!app.search_is_open()));
}
