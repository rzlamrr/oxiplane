//! The bot token form on the phone step: reached by its link, left by Back,
//! and a text that is no token is answered in place.
use super::BotSignIn;
use crate::ui::app::QuillApp;
use crate::ui::connect_ui::ConnectStage;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QuillShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use quill::telegram::envelope::AuthorizationState;

fn phone_step(cx: &mut TestAppContext) -> (Entity<QuillApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| {
            QuillApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("wait-phone")))
        });
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QuillShell::new(view));
        Root::new(shell, window, cx)
    });
    let Some(app) = slot.borrow().clone() else {
        panic!("the window opened");
    };
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    draw(&mut vcx);
    (app, vcx)
}

fn draw(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    vcx.update(|window, cx| window.render_frame(cx));
}

fn open_form(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) {
    app.update_in(vcx, |app, window, cx| app.open_bot_form(window, cx));
    draw(vcx);
}

fn form(app: &Entity<QuillApp>, vcx: &VisualTestContext) -> (BotSignIn, String) {
    app.read_with(vcx, |app, cx| {
        let token = app.auth_ui.bot_token_input.read(cx).value().to_string();
        (app.auth_ui.bot_sign_in, token)
    })
}

#[gpui_kit::test]
fn the_form_takes_typing_at_once_and_back_drops_it(cx: &mut TestAppContext) {
    let (app, mut vcx) = phone_step(cx);
    assert!(vcx.debug_bounds("bot-token-form").is_none());
    open_form(&app, &mut vcx);
    assert!(vcx.debug_bounds("bot-token-form").is_some());
    vcx.simulate_input("12:ab");
    draw(&mut vcx);
    assert_eq!(form(&app, &vcx), (BotSignIn::Token, "12:ab".into()));
    app.update_in(&mut vcx, |app, window, cx| app.close_bot_form(window, cx));
    draw(&mut vcx);
    assert!(vcx.debug_bounds("bot-token-form").is_none());
    assert_eq!(form(&app, &vcx), (BotSignIn::Phone, String::new()));
}

#[gpui_kit::test]
fn enter_on_no_token_says_so_until_the_next_edit(cx: &mut TestAppContext) {
    let (app, mut vcx) = phone_step(cx);
    open_form(&app, &mut vcx);
    vcx.simulate_input("nope");
    vcx.simulate_keystrokes("enter");
    draw(&mut vcx);
    assert!(vcx.debug_bounds("bot-token-malformed").is_some());
    assert_eq!(form(&app, &vcx), (BotSignIn::Malformed, "nope".into()));
    vcx.simulate_keystrokes("backspace");
    draw(&mut vcx);
    assert!(vcx.debug_bounds("bot-token-malformed").is_none());
    assert_eq!(form(&app, &vcx), (BotSignIn::Token, "nop".into()));
}

#[gpui_kit::test]
fn the_token_goes_with_the_phone_step(cx: &mut TestAppContext) {
    let (app, mut vcx) = phone_step(cx);
    open_form(&app, &mut vcx);
    vcx.simulate_input("12:ab");
    app.update_in(&mut vcx, |app, _, cx| {
        app.auth_demo.stage = ConnectStage::Shown(AuthorizationState::WaitPassword {
            has_recovery_email: false,
        });
        cx.notify();
    });
    draw(&mut vcx);
    assert_eq!(form(&app, &vcx), (BotSignIn::Phone, String::new()));
}
