//! The question before a sticker, a GIF or a voice message goes out.
use crate::ui::app::QuillApp;
use crate::ui::task_rig_tests::*;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{Entity, KeyDownEvent, KeyUpEvent, Keystroke, TestAppContext, VisualTestContext};
use quill::oxi::options::{self, SmallOptions};
use quill::telegram::envelope::MessageContent;

fn asking(cx: &mut TestAppContext) -> (Entity<QuillApp>, VisualTestContext) {
    let (app, vcx) = demo_app(cx);
    options::install(SmallOptions {
        sticker_confirmation: true,
        gif_confirmation: true,
        voice_confirmation: true,
        ..SmallOptions::OFF
    });
    (app, vcx)
}

/// The boxes open with an animation and take clicks after it.
fn settle(vcx: &mut VisualTestContext) {
    frames(vcx);
    vcx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    frames(vcx);
}

fn asked(vcx: &mut VisualTestContext) -> bool {
    settle(vcx);
    vcx.update(|window, _| window.try_find("send-ask-ok").is_some())
}

fn click(vcx: &mut VisualTestContext, id: &'static str) {
    vcx.update(|window, cx| window.click(id, cx));
    settle(vcx);
}

fn stickers(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) -> usize {
    app.read_with(vcx, |app, _| {
        app.session()
            .and_then(|session| session.histories.get(&CHAT.0))
            .map_or(0, |history| {
                history
                    .ordered()
                    .into_iter()
                    .filter(|message| matches!(message.content, MessageContent::Sticker(_)))
                    .count()
            })
    })
}

fn pick_sticker(app: &Entity<QuillApp>, vcx: &mut VisualTestContext) {
    app.update_in(vcx, |app, window, cx| {
        app.send_sticker_cell(&sticker(1), window, cx)
    });
}

#[gpui_kit::test]
fn a_sticker_goes_out_only_after_send(cx: &mut TestAppContext) {
    let (app, mut vcx) = asking(cx);
    let vcx = &mut vcx;
    let before = stickers(&app, vcx);
    pick_sticker(&app, vcx);
    assert!(asked(vcx));
    assert_eq!(stickers(&app, vcx), before);
    click(vcx, "send-ask-cancel");
    assert!(!asked(vcx));
    assert_eq!(stickers(&app, vcx), before, "Cancel drops it");
    pick_sticker(&app, vcx);
    assert!(asked(vcx));
    click(vcx, "send-ask-ok");
    assert!(!asked(vcx));
    assert_eq!(stickers(&app, vcx), before + 1);
}

#[gpui_kit::test]
fn escape_drops_the_sticker(cx: &mut TestAppContext) {
    let (app, mut vcx) = asking(cx);
    let vcx = &mut vcx;
    let before = stickers(&app, vcx);
    pick_sticker(&app, vcx);
    assert!(asked(vcx));
    vcx.simulate_keystrokes("escape");
    assert!(!asked(vcx));
    assert_eq!(stickers(&app, vcx), before);
}

#[gpui_kit::test]
fn enter_sends_the_sticker(cx: &mut TestAppContext) {
    let (app, mut vcx) = asking(cx);
    let vcx = &mut vcx;
    let before = stickers(&app, vcx);
    pick_sticker(&app, vcx);
    assert!(asked(vcx));
    // The focused button acts when the key comes up.
    let keystroke = Keystroke::parse("enter").expect("a key");
    vcx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    vcx.simulate_event(KeyUpEvent { keystroke });
    assert!(!asked(vcx));
    assert_eq!(stickers(&app, vcx), before + 1);
}

/// The answer never reaches another chat than the one it was asked in.
#[gpui_kit::test]
fn another_chat_does_not_get_the_sticker(cx: &mut TestAppContext) {
    let (app, mut vcx) = asking(cx);
    let vcx = &mut vcx;
    pick_sticker(&app, vcx);
    app.update_in(vcx, |app, window, cx| {
        app.select_listed_chat(OTHER, window, cx)
    });
    assert!(!asked(vcx));
}

#[gpui_kit::test]
fn cancel_keeps_the_voice_message_and_send_sends_it(cx: &mut TestAppContext) {
    let (app, mut vcx) = asking(cx);
    let vcx = &mut vcx;
    record(&app, vcx);
    let before = voice_captions(&app, vcx).len();
    app.update_in(vcx, |app, window, cx| app.send_recording(window, cx));
    assert!(asked(vcx));
    assert_eq!(voice_captions(&app, vcx).len(), before);
    click(vcx, "send-ask-cancel");
    assert!(!asked(vcx));
    assert!(app.read_with(vcx, |app, _| app.recording_active()));
    app.update_in(vcx, |app, window, cx| app.send_recording(window, cx));
    assert!(asked(vcx));
    click(vcx, "send-ask-ok");
    assert!(!app.read_with(vcx, |app, _| app.recording_active()));
    assert_eq!(voice_captions(&app, vcx).len(), before + 1);
}
