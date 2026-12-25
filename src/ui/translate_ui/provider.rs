//! Who translates: Telegram, or a provider of `quill::translate::external`.
//! The choice is one of the translation prefs; the driver follows it.

use super::*;
use quill::translate::external::TranslateProvider;

impl QuillApp {
    /// Give the driver on screen the chosen provider. Runs before anything
    /// is asked for, so an account that was just opened or switched to
    /// follows too.
    pub(super) fn sync_translate_provider(&mut self) {
        let provider = self.preferences.translate.prefs.provider;
        let changed = self
            .live
            .as_mut()
            .is_some_and(|live| live.driver.set_translate_provider(provider));
        if changed {
            // What the scans knew to be translated no longer is.
            self.translate.pump.clear();
        }
    }

    /// Settings → Translation Provider. An open translate box asks the new
    /// provider at once; the editor's draft is Telegram's either way.
    pub(in crate::ui) fn choose_translate_provider(
        &mut self,
        provider: TranslateProvider,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.translate.prefs.provider == provider {
            return;
        }
        self.set_translate_prefs(cx, |prefs| prefs.provider = provider);
        self.sync_translate_provider();
        if let Some(shown) = self
            .screen
            .translate
            .dialog
            .as_mut()
            .and_then(TranslateDialog::current_box_mut)
            .filter(|shown| !matches!(shown.source, TranslateSource::RichDraft { .. }))
        {
            shown.tone = TranslationTone::Neutral;
            self.request_dialog_translation(cx);
        }
    }

    /// Whether `chat.is_translatable` decides about the chat's bar. It is
    /// part of Telegram's Premium translation: with another provider and
    /// neither Premium nor a channel that translates automatically, the bar
    /// follows the recent messages' language and a Hide kept on this device.
    pub(super) fn translate_flag_is_telegrams(&self, chat_id: ChatId) -> bool {
        !self.preferences.translate.prefs.provider.is_external()
            || self
                .session()
                .is_some_and(|s| s.is_premium() || s.chat_auto_translate(chat_id))
    }

    pub(super) fn chat_offers_translation(&self, chat_id: ChatId) -> bool {
        !self.translate_flag_is_telegrams(chat_id)
            || self
                .session()
                .is_some_and(|s| s.chat_is_translatable(chat_id))
    }

    /// The Translation Provider row: its name, where the text goes, and the
    /// menu of providers.
    pub(in crate::ui) fn translate_provider_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let current = self.preferences.translate.prefs.provider;
        let owner = cx.entity().downgrade();
        let title = tr(keys::Q_TRANSLATE_PROVIDER);
        let menu = Button::new("translate-provider")
            .label(current.name())
            .accessibility_label(format!("{title}: {}", current.name()))
            .outline()
            .small()
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for provider in TranslateProvider::ALL {
                    let owner = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(provider.name())
                            .checked(provider == current)
                            .on_click(move |_, _, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    this.choose_translate_provider(provider, cx);
                                });
                            }),
                    );
                }
                menu
            });
        let muted = muted_fg(cx);
        let row = div()
            .flex()
            .items_center()
            .gap_3()
            .w_full()
            .min_h(px(40.))
            .px_3()
            .py_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().child(title))
                    .when(current.is_external(), |column| {
                        column.child(div().text_xs().text_color(muted).child(tr_with(
                            keys::Q_TRANSLATE_PROVIDER_ABOUT,
                            &[("provider", current.name())],
                        )))
                    }),
            )
            .child(div().flex_none().child(menu))
            .into_any_element();
        self.setting_spot(&["language.translate_provider"], row, cx)
    }
}
