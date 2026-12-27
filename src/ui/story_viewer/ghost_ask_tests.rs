//! Ghost mode offered before a story, and off again after it.
use super::super::open_tests::{frames, open_app};
use super::StoryGhost;
use crate::ui::app::OxiApp;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use oxi::ids::ChatId;
use oxi::oxi::sending::{self, SendingPrefs};
use oxi::oxi::{OxiPrefs, set_shared_prefs, shared_prefs};
use oxi::story_viewer::StoryOpenScope;

const MAYA: ChatId = ChatId(52);

fn press_a_story(cx: &mut TestAppContext) -> (Entity<OxiApp>, VisualTestContext) {
    let (app, mut vcx) = open_app(cx, "ready-story-viewer");
    app.update(&mut vcx, |app, cx| app.close_story_viewer(cx));
    set_shared_prefs(OxiPrefs::default());
    sending::set(SendingPrefs::default());
    app.update(&mut vcx, |app, cx| {
        app.open_story_viewer(MAYA, 5, StoryOpenScope::Tray, cx);
    });
    frames(&mut vcx);
    (app, vcx)
}

fn press(vcx: &mut VisualTestContext, id: &'static str) {
    vcx.update(|window, cx| window.click(id, cx));
    frames(vcx);
}

fn watching(app: &Entity<OxiApp>, vcx: &VisualTestContext) -> bool {
    app.read_with(vcx, |app, _| app.stories.viewer.is_open())
}

#[gpui_kit::test]
fn ghost_mode_turned_on_for_a_story_ends_with_it(cx: &mut TestAppContext) {
    let (app, mut vcx) = press_a_story(cx);
    assert!(!watching(&app, &vcx), "it waits for the answer");
    press(&mut vcx, "story-ghost-on");
    assert!(watching(&app, &vcx));
    assert!(shared_prefs().ghost);
    app.update(&mut vcx, |app, cx| app.close_story_viewer(cx));
    frames(&mut vcx);
    assert!(!shared_prefs().ghost);
}

/// The next account's screen has a story state of its own, so what was turned
/// on for this one has to end as it leaves.
#[gpui_kit::test]
fn ghost_mode_for_a_story_ends_as_its_account_leaves(cx: &mut TestAppContext) {
    let (app, mut vcx) = press_a_story(cx);
    oxi::oxi::ghost::separate();
    press(&mut vcx, "story-ghost-on");
    let account = oxi::ids::AccountKey::primary();
    assert!(oxi::oxi::prefs(&account).ghost && !shared_prefs().ghost);
    app.update_in(&mut vcx, |app, window, cx| {
        app.end_account_surfaces(window, cx);
    });
    assert!(!oxi::oxi::prefs(&account).ghost);
}

#[gpui_kit::test]
fn just_watching_leaves_ghost_mode_off(cx: &mut TestAppContext) {
    let (app, mut vcx) = press_a_story(cx);
    press(&mut vcx, "story-ghost-off");
    assert!(watching(&app, &vcx) && !shared_prefs().ghost);
    assert!(sending::current().ask_before_story, "asked again next time");
}

#[gpui_kit::test]
fn dont_ask_again_opens_this_story_and_the_next(cx: &mut TestAppContext) {
    let (app, mut vcx) = press_a_story(cx);
    press(&mut vcx, "story-ghost-never");
    assert!(watching(&app, &vcx));
    assert!(!sending::current().ask_before_story);
}

#[gpui_kit::test]
fn escape_opens_nothing(cx: &mut TestAppContext) {
    let (app, mut vcx) = press_a_story(cx);
    vcx.simulate_keystrokes("escape");
    frames(&mut vcx);
    assert!(!watching(&app, &vcx));
    app.read_with(&vcx, |app, _| {
        assert_eq!(app.stories.ghost, StoryGhost::Unasked);
    });
}

#[gpui_kit::test]
fn stealth_mode_needs_no_ghost_mode(cx: &mut TestAppContext) {
    let (app, mut vcx) = press_a_story(cx);
    app.update(&mut vcx, |app, cx| {
        app.drop_story_ghost_ask(cx);
        if let Some(session) = app.demo_session.as_mut() {
            session.stories.stealth.active_until_date = i32::MAX;
        }
        app.open_story_viewer(MAYA, 5, StoryOpenScope::Tray, cx);
    });
    frames(&mut vcx);
    assert!(watching(&app, &vcx), "opened without asking");
}
