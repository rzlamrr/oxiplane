//! Oxi features in the interface: changing the switches, the menu of a
//! message deleted on Telegram, and the Edit History box. The page in
//! Settings is `settings_window/oxi.rs`; the rules are `oxi::oxi`.
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use super::message_menu_ui::{MenuRow, menu_row};
use super::message_text::format_unix_date_time;
use super::shell::{DialogKind, OxiShell};
use super::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::{ActiveTheme, WindowExt as _};
use gpui_kit::*;
use oxi::ids::{AccountKey, ChatId, MessageId};
use oxi::lang::{keys, tr};
use oxi::message_menu::order;
use oxi::oxi::OxiPrefs;
use oxi::oxi::kept::{can_be_read, editable_text};
use oxi::state::HistoryMessage;
use oxi::telegram::envelope::effective_content;

/// "Edit History" follows Copy Text's block, before Forward.
const EDIT_HISTORY: u8 = order::COPY_POST_LINK + 1;
/// "Read Up to Here" follows the replies' block.
const READ_UP_TO_HERE: u8 = order::VIEW_COMMENTS + 1;

impl OxiApp {
    /// Startup: the saved switches take effect. Tests keep them off, each
    /// on its own thread.
    pub(super) fn install_oxi_prefs() {
        #[cfg(test)]
        {
            oxi::oxi::prefs::isolate_for_tests();
            oxi::oxi::ghost::isolate_for_tests();
            oxi::oxi::look::isolate_for_tests();
            oxi::oxi::options::isolate_for_tests();
            oxi::oxi::sending::isolate_for_tests();
            oxi::oxi::display::isolate_for_tests();
            oxi::oxi::filters::engine::isolate_for_tests();
        }
        #[cfg(not(test))]
        {
            let paths = Self::appearance_paths();
            oxi::oxi::set_shared_prefs(oxi::oxi::prefs::load(&paths));
            oxi::oxi::ghost::set(oxi::oxi::ghost::load(&paths));
            oxi::oxi::look::set(oxi::oxi::look::load(&paths));
            oxi::oxi::options::install(oxi::oxi::options::load(&paths));
            oxi::oxi::sending::set(oxi::oxi::sending::load(&paths));
            oxi::oxi::display::set(oxi::oxi::display::load(&paths));
            oxi::oxi::filters::install(oxi::oxi::filters::rules::load(&paths));
        }
        Self::install_tool_prefs();
    }

    /// The switches as the account on screen has them.
    pub(super) fn oxi_prefs(&self) -> OxiPrefs {
        self.current_account()
            .map_or_else(oxi::oxi::shared_prefs, |account| oxi::oxi::prefs(&account))
    }

    /// The single funnel for the switches: change, persist, redraw every
    /// window (streamer mode is applied as a window draws). Ghost mode is
    /// changed for the account on screen, or for all: `oxi::oxi::ghost`.
    pub(super) fn set_oxi_prefs(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut OxiPrefs)) {
        let account = self.current_account();
        self.set_oxi_prefs_of(account.as_ref(), cx, f);
    }

    /// [`Self::set_oxi_prefs`] for `account`, on screen or not.
    pub(super) fn set_oxi_prefs_of(
        &mut self,
        account: Option<&AccountKey>,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut OxiPrefs),
    ) {
        let saved_kept = oxi::oxi::shared_prefs().save_kept;
        self.apply_oxi_prefs(account, cx, f);
        Self::save_oxi_prefs();
        let prefs = oxi::oxi::shared_prefs();
        // Every account's file, open now or not.
        if saved_kept
            && !prefs.save_kept
            && let Some(root) = self.accounts_root()
        {
            oxi::oxi::kept_store::forget_all(&root);
        }
    }

    /// The shared switches first: they hold what every account goes by once
    /// the scope says so.
    fn save_oxi_prefs() {
        let paths = Self::appearance_paths();
        oxi::oxi::prefs::save(&paths, &oxi::oxi::shared_prefs());
        oxi::oxi::ghost::save(&paths, &oxi::oxi::ghost::current());
    }

    /// "Separate for each account". Neither way changes what the account on
    /// screen has: every account starts from the shared choices, and turned
    /// off, this account's are everyone's.
    pub(super) fn set_separate_ghost(&mut self, on: bool, cx: &mut Context<Self>) {
        if on {
            oxi::oxi::ghost::separate();
        } else if let Some(account) = self.current_account() {
            oxi::oxi::ghost::share_from(&account);
        } else {
            oxi::oxi::ghost::set(oxi::oxi::ghost::GhostScope::Shared);
        }
        Self::save_oxi_prefs();
        cx.notify();
        cx.refresh_windows();
    }

    /// Settings' "Delete everything kept": asks first.
    pub(super) fn ask_forget_all_kept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = cx.entity().downgrade();
        let asked = self.session().map(|session| session.account.clone());
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (app, asked) = (app.clone(), asked.clone());
            alert
                .description(tr(keys::Q_OXI_FORGET_KEPT_ASK))
                .ok_text(tr(keys::BOX_DELETE))
                .cancel_text(tr(keys::CANCEL))
                .show_cancel(true)
                .on_ok(move |_, _, cx| {
                    let _ = app.update(cx, |this, cx| {
                        // Another account may be on screen by now.
                        if this.session().map(|session| &session.account) != asked.as_ref() {
                            return;
                        }
                        match this.live.as_mut() {
                            Some(live) => live.driver.forget_all_kept(),
                            None => {
                                if let Some(session) = this.demo_session.as_deref_mut() {
                                    session.forget_all_kept();
                                }
                            }
                        }
                        cx.notify();
                    });
                    true
                })
        });
    }

    /// [`Self::set_oxi_prefs_of`] until the next change or start: nothing is
    /// saved.
    pub(super) fn apply_oxi_prefs(
        &mut self,
        account: Option<&AccountKey>,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut OxiPrefs),
    ) {
        let before = account.map_or_else(oxi::oxi::shared_prefs, oxi::oxi::prefs);
        let mut prefs = before;
        f(&mut prefs);
        match account {
            Some(account) => oxi::oxi::ghost::set_prefs_of(account, prefs),
            None => oxi::oxi::set_shared_prefs(prefs),
        }
        // Hidden or shown again at once, not at the next input.
        self.sync_presence();
        if prefs.streamer != before.streamer {
            super::capture_block::streamer_mode_changed(cx);
        }
        // The tray's rows say what a click does now.
        oxi::wake::CHROME.poke();
        cx.notify();
        cx.refresh_windows();
    }

    /// The menu of a message that is only on this device: nothing Telegram
    /// would have to answer.
    pub(super) fn deleted_message_rows(
        &self,
        chat_id: ChatId,
        message: &HistoryMessage,
        cx: &mut Context<Self>,
    ) -> Vec<MenuRow> {
        let message_id = message.id;
        let protected = self
            .session()
            .is_some_and(|session| session.chat_has_protected_content(chat_id));
        let text = editable_text(effective_content(
            &message.content,
            message.ephemeral.as_ref(),
        ))
        .filter(|_| !protected);
        let mut rows = Vec::new();
        if let Some(text) = text {
            rows.push(menu_row(
                order::COPY_TEXT,
                IconName::Copy,
                "menu-copy",
                tr(keys::Q_CHAT_COPY_TEXT),
                false,
                &self.frame.menu.items,
                cx,
                move |this, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    this.close_message_menu();
                    cx.notify();
                },
            ));
        }
        rows.extend(self.edit_history_row(chat_id, message_id, cx));
        rows.push(menu_row(
            order::DELETE,
            IconName::Trash,
            "menu-remove-copy",
            tr(keys::Q_OXI_REMOVE_COPY),
            true,
            &self.frame.menu.items,
            cx,
            move |this, _, cx| {
                this.close_message_menu();
                if let Some(session) = this.oxi_session_mut() {
                    session.forget_kept_messages(chat_id, &[message_id]);
                }
                cx.notify();
            },
        ));
        rows
    }

    /// "Edit History", for a message whose earlier text was kept.
    pub(super) fn edit_history_row(
        &self,
        chat_id: ChatId,
        message_id: MessageId,
        cx: &mut Context<Self>,
    ) -> Option<MenuRow> {
        if self.session()?.oxi.versions(chat_id, message_id).is_empty() {
            return None;
        }
        Some(menu_row(
            EDIT_HISTORY,
            IconName::Clock,
            "menu-edit-history",
            tr(keys::Q_OXI_EDIT_HISTORY),
            false,
            &self.frame.menu.items,
            cx,
            move |this, _, cx| {
                this.close_message_menu();
                this.chat_ui.edit_history = Some((chat_id, message_id));
                cx.notify();
            },
        ))
    }

    /// "Read Up to Here", while ghost mode holds read receipts back.
    /// `album` is what the menu acts on: the message, or its whole album.
    pub(super) fn read_up_to_here_row(
        &self,
        message: &HistoryMessage,
        album: &[MessageId],
        cx: &mut Context<Self>,
    ) -> Option<MenuRow> {
        let chat_id = message.chat_id;
        if !self.oxi_prefs().hides(oxi::oxi::Hide::Read)
            || !can_be_read(message)
            || self.session()?.is_saved_messages(chat_id)
        {
            return None;
        }
        let last = album.iter().copied().max().unwrap_or(message.id);
        Some(menu_row(
            READ_UP_TO_HERE,
            IconName::CheckCheck,
            "menu-read-up-to-here",
            tr(keys::Q_OXI_READ_UP_TO_HERE),
            false,
            &self.frame.menu.items,
            cx,
            move |this, _, cx| {
                this.close_message_menu();
                if let Some(live) = this.live.as_mut()
                    && live.driver.read_up_to_message(chat_id, last).is_err()
                {
                    this.set_note(StatusNote::error(tr(keys::Q_OXI_READ_FAILED)));
                }
                cx.notify();
            },
        ))
    }

    pub(super) fn oxi_session_mut(&mut self) -> Option<&mut oxi::state::Session> {
        match self.live.as_mut() {
            Some(live) => Some(&mut live.driver.session),
            None => self.demo_session.as_deref_mut(),
        }
    }

    fn close_edit_history(&mut self, cx: &mut Context<Self>) {
        self.chat_ui.edit_history = None;
        cx.notify();
    }

    /// The box's texts, newest first, each under when it was written.
    fn edit_history_entries(&self) -> Vec<(SharedString, String)> {
        let Some((chat_id, message_id)) = self.chat_ui.edit_history else {
            return Vec::new();
        };
        let Some(session) = self.session() else {
            return Vec::new();
        };
        let current = session
            .loaded_message(chat_id, message_id)
            .and_then(|message| editable_text(&message.content))
            .map(|text| (tr(keys::Q_OXI_CURRENT_TEXT).into(), text));
        let earlier = session.oxi.versions(chat_id, message_id).iter().rev();
        current
            .into_iter()
            .chain(earlier.map(|version| {
                let date = format_unix_date_time(i64::from(version.date));
                (date.into(), version.text.clone())
            }))
            .collect()
    }

    fn build_edit_history_dialog(
        app: &Entity<OxiApp>,
        shell: &Entity<OxiShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            OxiShell::on_close_kind(app, shell, DialogKind::EditHistory, |this, _, cx| {
                this.close_edit_history(cx);
            });
        app.update(cx, |this, cx| {
            let entries = this.edit_history_entries();
            let muted = cx.theme().muted_foreground;
            let body = div()
                .debug_selector(|| "edit-history".into())
                .flex()
                .flex_col()
                .gap_4()
                .children(entries.into_iter().map(|(when, text)| {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(muted).child(when))
                        .child(div().text_sm().child(text))
                }));
            dialog
                .overlay(true)
                .title(super::shell::dialog_title(tr(keys::Q_OXI_EDIT_HISTORY)))
                .content(super::shell::one_shot_dialog_content(
                    body.into_any_element(),
                ))
                .on_close(on_close)
        })
    }
}

super::shell::register_dialogs! {
    EditHistory => DialogSpec::new(
        3952,
        |app| app.chat_ui.edit_history.is_some(),
        OxiApp::build_edit_history_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_edit_history(cx)),
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "oxi_tests.rs"]
mod tests;
