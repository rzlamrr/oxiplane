#![cfg(test)]
#![cfg(feature = "demo-capture")]
//! The first-run onboarding in the UI (needs the `demo-capture` feature
//! for gpui-kit's test support): the notice leads to the sign-in screen,
//! signing in to the highlights and the layout choice over the app, and
//! finishing is remembered; the replay from Settings › Advanced goes
//! straight on to them.

use crate::ui::app::OxiApp;
use crate::ui::first_run_state::FirstRun;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::OxiShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use oxi::layout_style::LayoutStyle;

fn new_app(cx: &mut TestAppContext, demo: &'static str) -> (Entity<OxiApp>, VisualTestContext) {
    let root = oxi::scratch::process_dir("oxi-first-run-ui");
    oxi::settings::use_isolated_app_root(root);
    cx.update(gpui_kit::init);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view =
            cx.new(|cx| OxiApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named(demo))));
        let shell = cx.new(|_| OxiShell::new(view.clone()));
        *slot_in.borrow_mut() = Some(view);
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("app view");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    (app, vcx)
}

fn frames(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

fn click(vcx: &mut VisualTestContext, selector: &'static str) {
    let bounds = vcx.debug_bounds(selector).expect(selector);
    vcx.simulate_click(bounds.center(), Modifiers::default());
    frames(vcx);
}

fn cards_have_the_keys(app: &Entity<OxiApp>, vcx: &mut VisualTestContext) -> bool {
    app.update_in(vcx, |app, window, cx| {
        app.frame.focus_first_run.contains_focused(window, cx)
    })
}

#[gpui_kit::test]
fn the_notice_leads_to_sign_in_and_signing_in_to_the_cards(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx, "first-run-notice");
    frames(&mut vcx);
    assert!(vcx.debug_bounds("first-run-card").is_none());
    click(&mut vcx, "first-run-understand");
    vcx.read(|cx| {
        let app = app.read(cx);
        assert!(matches!(app.first_run, FirstRun::SignIn));
        assert!(!app.first_run_active(), "the sign-in screen is in use");
    });
    assert!(vcx.debug_bounds("first-run-understand").is_none());
    assert!(vcx.debug_bounds("first-run-card").is_none());

    // The account signs in: its session takes the signed-out one's place.
    let sink = std::sync::Arc::new(oxi::diagnostics::MemorySink::new());
    let session = Box::new(crate::ui::demo::seed_ready_chats_session(sink));
    app.update(&mut vcx, |app, cx| {
        app.demo_session = Some(session);
        cx.notify();
    });
    frames(&mut vcx);
    vcx.read(|cx| {
        assert!(matches!(
            app.read(cx).first_run,
            FirstRun::Highlights { .. }
        ));
    });
    assert!(cards_have_the_keys(&app, &mut vcx));
    assert!(vcx.debug_bounds("first-run-start").is_none());

    click(&mut vcx, "first-run-continue");
    vcx.read(|cx| assert!(matches!(app.read(cx).first_run, FirstRun::Style { .. })));
    click(&mut vcx, "first-run-start");
    vcx.read(|cx| assert!(matches!(app.read(cx).first_run, FirstRun::Done)));
    assert!(vcx.debug_bounds("first-run-start").is_none());
    let root = oxi::settings::safe_app_root().expect("isolated root");
    assert!(
        !oxi::settings::first_run_pending(&root),
        "finishing is remembered"
    );
}

#[gpui_kit::test]
fn the_replay_from_settings_shows_over_the_signed_in_app(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx, "ready-settings-advanced");
    frames(&mut vcx);
    assert!(vcx.debug_bounds("first-run-understand").is_none());
    vcx.update(|window, cx| app.update(cx, |app, cx| app.replay_first_run(window, cx)));
    frames(&mut vcx);
    vcx.read(|cx| {
        let app = app.read(cx);
        assert!(matches!(app.first_run, FirstRun::Notice { .. }));
        assert!(!app.settings.open(), "the settings dialog closes");
    });
    click(&mut vcx, "first-run-understand");
    click(&mut vcx, "first-run-continue");
    click(&mut vcx, "first-run-start");
    vcx.read(|cx| assert!(matches!(app.read(cx).first_run, FirstRun::Done)));
    assert!(vcx.debug_bounds("first-run-start").is_none());
}

/// The layout card writes the pref the Settings card writes and stays up;
/// Escape finishes onboarding with the pref as it was.
#[gpui_kit::test]
fn the_style_card_picks_the_layout_and_escape_finishes(cx: &mut TestAppContext) {
    let _prefs = crate::ui::appearance::own_appearance_prefs("oxi-first-run-style");
    let (app, mut vcx) = new_app(cx, "first-run-style");
    frames(&mut vcx);
    vcx.read(|cx| assert!(matches!(app.read(cx).first_run, FirstRun::Style { .. })));
    // The app the pick changes is drawn behind the card, which leaves most
    // of it in view.
    let chats = vcx.debug_bounds("chat-list-rows").expect("the chat list");
    let card = vcx.debug_bounds("first-run-card").expect("the card");
    let covered = card.intersect(&chats).size;
    assert!(
        covered.width * 2. < chats.size.width || covered.height * 2. < chats.size.height,
        "{card:?} over {chats:?}"
    );
    // The two tiles share a row; one under the other makes a tall card.
    let classic = vcx.debug_bounds("layout-option-classic").expect("Classic");
    let floating = vcx
        .debug_bounds("layout-option-floating")
        .expect("Floating");
    assert_eq!(classic.top(), floating.top());
    assert!(classic.right() <= floating.left());
    click(&mut vcx, "layout-option-floating");
    vcx.read(|cx| {
        let app = app.read(cx);
        assert_eq!(app.appearance.layout, LayoutStyle::Floating);
        assert!(
            matches!(app.first_run, FirstRun::Style { .. }),
            "picking does not leave the card"
        );
    });
    assert_eq!(OxiApp::load_appearance().layout, LayoutStyle::Floating);
    // No wallpaper is set: the card offers one.
    assert!(vcx.debug_bounds("layout-wallpaper-offer").is_some());

    assert!(vcx.debug_bounds("first-run-card").is_some());

    // Escape: the topmost layer is the card.
    let dismissed = app.update_in(&mut vcx, |app, window, cx| {
        app.dismiss_topmost_layer(window, cx)
    });
    assert!(dismissed);
    frames(&mut vcx);
    vcx.read(|cx| {
        let app = app.read(cx);
        assert!(matches!(app.first_run, FirstRun::Done));
        assert_eq!(app.appearance.layout, LayoutStyle::Floating);
    });
}

/// The app shows behind the cards but does not answer: neither a press
/// beside the card nor a shortcut reaches it, and Escape goes one card on.
#[gpui_kit::test]
fn the_app_behind_the_cards_takes_no_input(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx, "first-run-highlights");
    frames(&mut vcx);
    let open = |vcx: &mut VisualTestContext| {
        vcx.read(|cx| app.read(cx).session().and_then(|s| s.open_chat_id()))
    };
    let before = open(&mut vcx);
    let chats = vcx.debug_bounds("chat-list-rows").expect("the chat list");
    for y in [0.2, 0.4, 0.6] {
        let row = gpui_kit::point(chats.center().x, chats.top() + chats.size.height * y);
        vcx.simulate_click(row, Modifiers::default());
        frames(&mut vcx);
    }
    assert_eq!(open(&mut vcx), before, "no chat opened behind the card");
    // The title bar stays uncovered for the window's buttons; its search
    // waits.
    click(&mut vcx, "title-strip-buttons");
    assert!(!vcx.read(|cx| app.read(cx).search_is_open()));
    assert!(app.update_in(&mut vcx, |app, window, cx| app.shortcut_blocked(window, cx)));

    for style_next in [true, false] {
        assert!(app.update_in(&mut vcx, |app, window, cx| {
            app.dismiss_topmost_layer(window, cx)
        }));
        frames(&mut vcx);
        vcx.read(|cx| match &app.read(cx).first_run {
            FirstRun::Style { .. } => assert!(style_next),
            FirstRun::Done => assert!(!style_next),
            _ => panic!("Escape goes one card on"),
        });
    }
    assert!(!app.update_in(&mut vcx, |app, window, cx| app.shortcut_blocked(window, cx)));
}
