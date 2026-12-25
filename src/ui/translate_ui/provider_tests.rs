//! Choosing a translation provider, against the translate demo.

use super::dialog_state::{TranslateBox, TranslateStage};
use super::pump_tests::{CHANNEL, new_app};
use super::{RichMessageContent, TranslateSource, TranslationTone};
use core::prelude::v1::test;
use gpui_kit::TestAppContext;
use quill::translate::external::TranslateProvider;

/// Telegram's translator needs Premium and Telegram's own suggestion for
/// entire chats; another provider needs neither.
#[gpui_kit::test]
fn an_external_provider_offers_the_bar_without_premium(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    app.update(&mut vcx, |app, cx| {
        app.set_translate_prefs(cx, |prefs| prefs.provider = TranslateProvider::Telegram);
        let session = app.session_mut().expect("the demo session");
        session.payments.premium_option = Some(false);
        session
            .messages
            .translate
            .translatable_chats
            .remove(&CHANNEL.0);
        assert!(app.translate_bar_model(CHANNEL).is_none());
        app.choose_translate_provider(TranslateProvider::Google, cx);
        assert!(app.translate_bar_model(CHANNEL).is_some());
        // Hide stays on this device, and the header menu brings it back.
        app.set_translate_bar_hidden(CHANNEL, true, cx);
        assert!(app.translate_bar_model(CHANNEL).is_none());
        assert!(app.chat_translate_menu_offered(CHANNEL));
        app.set_translate_bar_hidden(CHANNEL, false, cx);
        assert!(app.translate_bar_model(CHANNEL).is_some());
        app.choose_translate_provider(TranslateProvider::Telegram, cx);
        assert!(app.translate_bar_model(CHANNEL).is_none());
    });
}

/// With Premium, Telegram's own flag still decides.
#[gpui_kit::test]
fn a_premium_account_keeps_telegrams_flag(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    app.update(&mut vcx, |app, cx| {
        app.choose_translate_provider(TranslateProvider::Yandex, cx);
        assert!(app.translate_bar_model(CHANNEL).is_some());
        let session = app.session_mut().expect("the demo session");
        session
            .messages
            .translate
            .translatable_chats
            .remove(&CHANNEL.0);
        assert!(app.translate_bar_model(CHANNEL).is_none());
        app.choose_translate_provider(TranslateProvider::Telegram, cx);
    });
}

/// The editor's draft is translated by Telegram whatever is chosen, so its
/// tone and its request stay.
#[gpui_kit::test]
fn a_drafts_tone_survives_another_provider(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    vcx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.set_translate_prefs(cx, |prefs| prefs.provider = TranslateProvider::Telegram);
            for (source, kept) in [
                (
                    TranslateSource::RichDraft {
                        chat_id: CHANNEL,
                        rich: RichMessageContent {
                            blocks: Vec::new(),
                            is_full: true,
                            quote_texts: Default::default(),
                        },
                    },
                    TranslationTone::Formal,
                ),
                (
                    TranslateSource::Selection {
                        chat_id: CHANNEL,
                        text: "hola".into(),
                    },
                    TranslationTone::Neutral,
                ),
            ] {
                let mut shown = TranslateBox::new(source);
                shown.tone = TranslationTone::Formal;
                app.new_translate_dialog(TranslateStage::Box(shown), "en", window, cx);
                app.choose_translate_provider(TranslateProvider::Google, cx);
                let shown = app
                    .translate
                    .dialog
                    .as_ref()
                    .and_then(|dialog| dialog.current_box())
                    .expect("the box");
                assert_eq!(shown.tone, kept);
                app.close_translate_dialog(cx);
                app.choose_translate_provider(TranslateProvider::Telegram, cx);
            }
        });
    });
}
