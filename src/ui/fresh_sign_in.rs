//! "Sign in again" on the card of an account whose local data has no key
//! (`StartupFailure::data_has_no_key`). Trying again helps only a user who
//! can restore the key; for anyone else the card was a dead end. The
//! data cannot be opened without the key, so signing in again deletes it,
//! and asks first (docs/decisions/startup-key-recovery.md).
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use super::confirm_boxes::{Ask, confirm_box};
use super::shell::{DialogKind, OxiShell};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::*;
use oxi::ids::AccountKey;
use oxi::lang::{keys, tr};
use oxi::telegram::envelope::AuthorizationState;

/// The question on the sign-in card. Cancel, the confirm and a new
/// connection (`start_connection`) end it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) enum FreshSignIn {
    #[default]
    Idle,
    /// The box asks whether to delete this account's data.
    Confirm(AccountKey),
}

impl OxiApp {
    /// Whether the card on screen offers to sign in again.
    pub(super) fn offers_fresh_sign_in(&self) -> bool {
        matches!(
            self.current_auth(),
            AuthorizationState::StartupFailed(failure) if failure.data_has_no_key()
        )
    }

    pub(super) fn ask_fresh_sign_in(&mut self, cx: &mut Context<Self>) {
        if !self.offers_fresh_sign_in() {
            return;
        }
        let Some(account) = self.current_account() else {
            return;
        };
        self.auth_ui.fresh_sign_in = FreshSignIn::Confirm(account);
        self.open_box(DialogKind::FreshSignIn);
        cx.notify();
    }

    fn cancel_fresh_sign_in(&mut self, cx: &mut Context<Self>) {
        self.auth_ui.fresh_sign_in = Default::default();
        cx.notify();
    }

    fn confirm_fresh_sign_in(&mut self, cx: &mut Context<Self>) {
        let FreshSignIn::Confirm(account) = std::mem::take(&mut self.auth_ui.fresh_sign_in) else {
            return;
        };
        cx.notify();
        // The answer is for the account and the card it was asked about.
        if !self.offers_fresh_sign_in() || self.current_account().as_ref() != Some(&account) {
            return;
        }
        if let Some(root) = self.accounts_root() {
            self.begin_account_wipe(root, account, cx);
        }
    }

    fn build_fresh_sign_in_dialog(
        app: &Entity<OxiApp>,
        shell: &Entity<OxiShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        confirm_box(
            app,
            shell,
            dialog,
            DialogKind::FreshSignIn,
            Ask {
                title: tr(keys::Q_STARTUP_SIGN_IN_AGAIN_TITLE).into(),
                text: tr(keys::Q_STARTUP_SIGN_IN_AGAIN_TEXT).into(),
                confirm: tr(keys::Q_STARTUP_SIGN_IN_AGAIN_CONFIRM).into(),
            },
            (Self::cancel_fresh_sign_in, Self::confirm_fresh_sign_in),
            cx,
        )
    }
}

crate::ui::shell::register_dialogs! {
    /// "Sign in again?" for an account whose local data has no key.
    FreshSignIn => DialogSpec::new(
        3210,
        |app| matches!(app.auth_ui.fresh_sign_in, FreshSignIn::Confirm(_)),
        OxiApp::build_fresh_sign_in_dialog,
    )
    .close(|app, _, cx| app.cancel_fresh_sign_in(cx)),
}
