//! Sign-in with a bot token: a form that takes the phone form's place on
//! the phone step, the only one where TDLib takes a token.
#![deny(clippy::indexing_slicing)]

use super::app::QuillApp;
use super::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::input::{Input, InputContentType, InputEditsEvent, InputState};
use gpui_kit::component::*;
use gpui_kit::*;
use quill::auth::{AuthView, is_bot_token};
use quill::lang::{keys, tr};
use quill::telegram::envelope::AuthorizationState;
use zeroize::Zeroize;

/// Which form the phone step shows. Leaving the step, by a sign-in or any
/// other way, ends in `Phone` ([`QuillApp::sync_bot_sign_in`]).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BotSignIn {
    /// The phone form, with a link to the other.
    #[default]
    Phone,
    Token,
    /// The token form, where what was submitted cannot be a token: nothing
    /// went out. The next edit leaves it.
    Malformed,
}

/// The token field. Masked: a token is a password.
pub(super) fn token_input(window: &mut Window, cx: &mut Context<QuillApp>) -> Entity<InputState> {
    let input = cx.new(|cx| {
        InputState::new(window, cx)
            .masked(true)
            .placeholder(tr(keys::Q_MISC_BOT_TOKEN))
            .submit_on_enter(true)
    });
    cx.subscribe(&input, |this, _, event: &InputEditsEvent, cx| {
        // The Enter that submits also reaches the field as text: a line
        // break it drops, which is an edit of nothing.
        let edited = event
            .edits()
            .iter()
            .any(|(edit, _)| edit.start_byte != edit.old_end_byte.max(edit.new_end_byte));
        if edited && this.auth_ui.bot_sign_in == BotSignIn::Malformed {
            this.auth_ui.bot_sign_in = BotSignIn::Token;
            cx.notify();
        }
    })
    .detach();
    input
}

impl QuillApp {
    /// The token form is on screen.
    pub(super) fn bot_form_visible(&self, state: &AuthorizationState) -> bool {
        matches!(state, AuthorizationState::WaitPhoneNumber)
            && self.auth_ui.bot_sign_in != BotSignIn::Phone
    }

    /// Per frame: the form closes, and the token goes, with its step.
    pub(super) fn sync_bot_sign_in(
        &mut self,
        auth: &AuthorizationState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(auth, AuthorizationState::WaitPhoneNumber) {
            self.leave_bot_form(window, cx);
        }
    }

    fn leave_bot_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.auth_ui.bot_sign_in = BotSignIn::Phone;
        let input = self.auth_ui.bot_token_input.clone();
        if !input.read(cx).value().is_empty() {
            input.update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    /// The last error belongs to the form it was shown under.
    fn drop_auth_error(&mut self) {
        if let Some(live) = self.live.as_mut() {
            live.driver.session.auth_state.last_auth_error = None;
        }
    }

    pub(super) fn open_bot_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.auth_submit_busy() {
            return;
        }
        self.drop_auth_error();
        self.auth_ui.bot_sign_in = BotSignIn::Token;
        self.auth_ui
            .bot_token_input
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(super) fn close_bot_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.auth_submit_busy() {
            return;
        }
        self.drop_auth_error();
        self.leave_bot_form(window, cx);
        self.auth_ui
            .phone_input
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(super) fn submit_bot_token(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.auth_submit_busy() || !self.bot_form_visible(&self.current_auth()) {
            return;
        }
        let mut token = self
            .auth_ui
            .bot_token_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if is_bot_token(&token) {
            // The field keeps the token until the step is done: a refused
            // one is corrected, not pasted again.
            let sent = self.send_auth(|driver| driver.submit_bot_token(&token));
            if matches!(sent, Some(Err(_))) {
                self.set_note(StatusNote::error(tr(
                    keys::Q_NOTES_COULDNT_SUBMIT_THE_BOT_TOKEN,
                )));
            }
        } else {
            self.drop_auth_error();
            self.auth_ui.bot_sign_in = BotSignIn::Malformed;
        }
        token.zeroize();
        cx.notify();
    }

    /// The card's title and text while the token form is on it.
    pub(super) fn bot_form_view(&self, view: &mut AuthView) {
        view.title = tr(keys::Q_MISC_BOT_TOKEN);
        view.body = tr(keys::Q_MISC_ENTER_THE_TOKEN_FROM_BOTFATHER).to_string();
    }

    /// The token field, Continue, the error and Back.
    pub(super) fn bot_form(
        &mut self,
        busy: bool,
        locked: bool,
        errors: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let malformed = (self.auth_ui.bot_sign_in == BotSignIn::Malformed).then(|| {
            div()
                .id("bot-token-malformed")
                .debug_selector(|| "bot-token-malformed".into())
                .role(Role::Alert)
                .w_full()
                .text_sm()
                .text_center()
                .text_color(cx.theme().danger)
                .child(tr(keys::Q_MISC_BOT_TOKEN_INVALID))
        });
        div()
            .id("bot-token-form")
            .debug_selector(|| "bot-token-form".into())
            .w_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                Input::new(&self.auth_ui.bot_token_input)
                    .aria_label(tr(keys::Q_MISC_BOT_TOKEN))
                    .content_type(InputContentType::Password)
                    .h(px(40.)),
            )
            .child(
                Button::new("submit-bot-token")
                    .label(tr(keys::CONTINUE))
                    .primary()
                    .w_full()
                    .loading(busy)
                    .disabled(busy || locked)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.submit_bot_token(window, cx);
                    })),
            )
            .children(malformed)
            .children(errors)
            .child(
                Button::new("bot-token-back")
                    .label(tr(keys::Q_OPS_BACK))
                    .ghost()
                    .w_full()
                    .disabled(busy)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.close_bot_form(window, cx);
                    })),
            )
            .into_any_element()
    }

    /// "Log in as a bot", under the phone form.
    pub(super) fn bot_form_link(&self, busy: bool, cx: &mut Context<Self>) -> AnyElement {
        Button::new("bot-login")
            .label(tr(keys::Q_MISC_LOG_IN_AS_A_BOT))
            .ghost()
            .w_full()
            .disabled(busy)
            .on_click(cx.listener(|this, _, window, cx| this.open_bot_form(window, cx)))
            .into_any_element()
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "signin_bot_tests.rs"]
mod tests;
