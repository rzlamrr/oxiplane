//! The small options on the Oxi page of Settings.
use super::{ASKED, Row, SHOWN};
use crate::ui::app::QuillApp;
use crate::ui::task_rig_tests::{demo_app, frames};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{TestAppContext, VisualTestContext, px, size};
use quill::oxi::options::{self, PeerIdDisplay, SmallOptions};
use quill::settings_catalog::Page;

fn page(cx: &mut TestAppContext) -> VisualTestContext {
    let root = quill::scratch::process_dir("quill-oxi-options-ui");
    let _ = std::fs::create_dir_all(&root);
    quill::settings::use_isolated_app_root(root);
    let (app, mut vcx) = demo_app(cx);
    // Tall enough for the whole page.
    vcx.simulate_resize(size(px(1200.), px(2400.)));
    app.update(&mut vcx, |app, cx| {
        app.open_settings(Some(Page::Oxi), cx);
        cx.notify();
    });
    frames(&mut vcx);
    vcx
}

fn click(vcx: &mut VisualTestContext, id: &'static str) {
    vcx.update(|window, cx| window.click(id, cx));
    frames(vcx);
}

fn saved() -> SmallOptions {
    options::load(&QuillApp::appearance_paths())
}

#[gpui_kit::test]
fn a_switch_takes_effect_and_is_saved(cx: &mut TestAppContext) {
    let mut vcx = page(cx);
    assert_eq!(options::current(), SmallOptions::OFF);
    click(&mut vcx, "oxi.message_seconds");
    let expected = SmallOptions {
        show_message_seconds: true,
        ..SmallOptions::OFF
    };
    assert_eq!(options::current(), expected);
    assert_eq!(saved(), expected);
}

#[gpui_kit::test]
fn the_id_choice_takes_effect_and_is_saved(cx: &mut TestAppContext) {
    let mut vcx = page(cx);
    click(&mut vcx, "oxi-peer-id-telegram");
    assert_eq!(options::current().show_peer_id, PeerIdDisplay::TelegramApi);
    assert_eq!(saved().show_peer_id, PeerIdDisplay::TelegramApi);
    click(&mut vcx, "oxi-peer-id-hidden");
    assert_eq!(options::current().show_peer_id, PeerIdDisplay::Hidden);
}

/// Each row changes its own option and no other.
#[test]
fn every_row_has_an_option_of_its_own() {
    let rows: Vec<&Row> = SHOWN.iter().chain(&ASKED).collect();
    for (at, row) in rows.iter().enumerate() {
        let mut options = SmallOptions::OFF;
        (row.set)(&mut options, true);
        for (other, read) in rows.iter().enumerate() {
            assert_eq!((read.get)(&options), at == other, "{:?}", read.ids);
        }
    }
}
