//! The "From:" picker filters members with a field of its own, so the
//! message query typed before it opens is never replaced or reused.

use crate::ui::app::OxiApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::OxiShell;
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use oxi::telegram::envelope::MessageSender;

fn new_app(cx: &mut TestAppContext) -> (Entity<OxiApp>, VisualTestContext) {
    let root = oxi::scratch::process_dir("oxi-member-field");
    let _ = std::fs::create_dir_all(&root);
    oxi::settings::use_isolated_app_root(root);
    cx.update(gpui_kit::init);
    cx.update(crate::ui::bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| {
            OxiApp::new_with_demo(
                window,
                cx,
                None,
                Some(ScreenshotDemo::named("ready-search-in-chat")),
            )
        });
        let shell = cx.new(|_| OxiShell::new(view.clone()));
        *slot_in.borrow_mut() = Some(view);
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("app view");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    (app, vcx)
}

fn texts(app: &Entity<OxiApp>, vcx: &mut VisualTestContext) -> (String, String) {
    app.read_with(vcx, |app, cx| {
        (
            app.search_ui.chat_input.read(cx).value().to_string(),
            app.search_ui.member_input.read(cx).value().to_string(),
        )
    })
}

#[gpui_kit::test]
fn picking_a_sender_leaves_the_message_query_and_each_picker_starts_empty(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| {
        app.search_ui
            .chat_input
            .update(cx, |input, cx| input.set_value("hello", window, cx));
        app.toggle_chat_search_picker(window, cx);
        app.search_ui
            .member_input
            .update(cx, |input, cx| input.set_value("ann", window, cx));
    });
    assert_eq!(texts(&app, vcx), ("hello".into(), "ann".into()));

    app.update_in(vcx, |app, window, cx| {
        app.chat_search_pick_sender(Some(MessageSender::User { user_id: 5 }), window, cx);
    });
    assert_eq!(texts(&app, vcx).0, "hello");

    app.update_in(vcx, |app, window, cx| {
        app.toggle_chat_search_picker(window, cx);
    });
    assert_eq!(texts(&app, vcx), ("hello".into(), String::new()));

    // "User Messages" in a message's menu looks for all of them.
    let sender = MessageSender::User { user_id: 7 };
    app.update_in(vcx, |app, window, cx| {
        app.search_messages_of(sender, window, cx);
    });
    assert_eq!(texts(&app, vcx).0, "");
    app.read_with(vcx, |app, _| {
        let search = &app.session().expect("a session").search.chat_search;
        assert_eq!(search.sender(), Some(sender));
    });
}
