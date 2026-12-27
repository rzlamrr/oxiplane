//! The message tools in the interface: the menu's Details page, Repeat
//! Message and Forward for what Telegram does not forward, the progress bar
//! of such a forward, and the switches. Message shots are in `shot`; the
//! rules are `oxi::oxi::{details, resend, tools}`.
#![deny(clippy::indexing_slicing)]

mod find_hide;
pub(super) mod shot;
mod shot_picture;

use super::app::OxiApp;
use super::context_menu_keys::{MenuKeyTarget as _, row_key};
use super::menu_surface::RowHighlight as _;
use super::message_menu_state::MessageMenuPage;
use super::message_menu_ui::{MenuRow, menu_row, menu_separator};
use super::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use oxi::connect::RepeatAs;
use oxi::ids::{ChatId, MessageId};
use oxi::lang::{keys, tr};
use oxi::oxi::details::{Detail, message_details};
use oxi::oxi::resend::{self, Job};
use oxi::oxi::tools::{self, ToolPrefs};
use oxi::state::HistoryMessage;

/// Forward, where the menu's own row is not offered.
const FORWARD: u8 = 50;
/// "Repeat Message" follows Forward and Edit History.
const REPEAT: u8 = 53;
/// Select, where the menu's own row is not offered.
const SELECT: u8 = 70;
/// "Details" closes the actions, above the audience.
const DETAILS: u8 = 80;

impl OxiApp {
    /// Startup: the saved switches take effect. Tests keep them off, each
    /// on its own thread.
    pub(super) fn install_tool_prefs() {
        #[cfg(test)]
        tools::isolate_for_tests();
        #[cfg(not(test))]
        tools::set_prefs(tools::load(&Self::appearance_paths()));
    }

    /// The single funnel for the switches: change, persist, redraw.
    pub(super) fn set_tool_prefs(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut ToolPrefs),
    ) {
        let mut prefs = tools::prefs();
        f(&mut prefs);
        tools::set_prefs(prefs);
        tools::save(&Self::appearance_paths(), &prefs);
        cx.notify();
        cx.refresh_windows();
    }

    /// The tools' rows on the message menu's main page. `album` is what the
    /// menu acts on: the message, or its whole album.
    pub(super) fn message_tool_rows(
        &self,
        message: &HistoryMessage,
        album: &[MessageId],
        cx: &mut Context<Self>,
    ) -> Vec<MenuRow> {
        let Some(session) = self.session() else {
            return Vec::new();
        };
        let chat_id = message.chat_id;
        let copies = !message.pending()
            && resend::needs_copy(session, message)
            && resend::can_copy(session, message);
        let extended = self.message_ui.menu.extended();
        let prefs = tools::prefs();
        let repeats = prefs.repeat.shows(extended)
            && resend::repeatable(session, message)
            && self.composer_restriction().is_none();
        let details =
            prefs.details.shows(extended) && !message_details(session, message).is_empty();
        let items = &self.frame.menu.items;
        let mut rows = Vec::new();
        rows.extend(self.user_messages_row(message, extended, cx));
        rows.extend(self.hide_message_row(message, album, extended, cx));
        if copies {
            let ids = album.to_vec();
            rows.push(menu_row(
                FORWARD,
                IconName::Forward,
                "menu-forward",
                tr(keys::Q_CHAT_FORWARD),
                false,
                items,
                cx,
                move |this, window, cx| {
                    this.begin_forward_group(chat_id, ids.clone(), window, cx);
                    this.close_message_menu();
                    cx.notify();
                },
            ));
        }
        // A message kept after its deletion is no longer part of a selection.
        if copies && !message.is_deleted() {
            let ids = album.to_vec();
            rows.push(menu_row(
                SELECT,
                IconName::CircleCheck,
                "menu-select",
                tr(keys::Q_CHAT_SELECT),
                false,
                items,
                cx,
                move |this, _, cx| {
                    this.select_group(chat_id, ids.clone(), cx);
                    this.close_message_menu();
                    cx.notify();
                },
            ));
        }
        if repeats {
            let ids = album.to_vec();
            rows.push(menu_row(
                REPEAT,
                IconName::Repeat,
                "menu-repeat",
                tr(keys::Q_OXI_REPEAT_MESSAGE),
                false,
                items,
                cx,
                move |this, window, cx| {
                    let how = if window.modifiers().shift {
                        RepeatAs::Copy
                    } else {
                        RepeatAs::Forward
                    };
                    this.close_message_menu();
                    this.repeat_messages(chat_id, &ids, how, cx);
                },
            ));
        }
        if details {
            rows.push(menu_row(
                DETAILS,
                IconName::Info,
                "menu-details",
                tr(keys::Q_OXI_DETAILS_TITLE),
                false,
                items,
                cx,
                move |this, _, cx| {
                    this.message_ui.menu.show_page(MessageMenuPage::Details);
                    cx.notify();
                },
            ));
        }
        rows
    }

    fn repeat_messages(
        &mut self,
        chat_id: ChatId,
        ids: &[MessageId],
        how: RepeatAs,
        cx: &mut Context<Self>,
    ) {
        let sent = self
            .live
            .as_mut()
            .map(|live| live.driver.repeat_messages(chat_id, ids, how));
        if let Some(Err(_)) = sent {
            self.set_note(StatusNote::error(tr(
                keys::Q_MISC_CANNOT_FORWARD_THIS_MESSAGE,
            )));
        }
        cx.notify();
    }

    /// The menu's Details page: one row for each fact, copied by a click.
    pub(super) fn menu_details_page(
        &self,
        message: &HistoryMessage,
        cx: &mut Context<Self>,
    ) -> Vec<MenuRow> {
        let details = self
            .session()
            .map(|session| message_details(session, message))
            .unwrap_or_default();
        let mut rows = Vec::new();
        let mut order = 1;
        let mut block = None;
        for detail in details {
            if block.is_some_and(|block| block != detail.kind.block()) {
                rows.push(menu_separator(self.menu_look(), order));
                order += 1;
            }
            block = Some(detail.kind.block());
            rows.push(self.detail_row(order, detail, cx));
            order += 1;
        }
        rows
    }

    fn detail_row(&self, order: u8, detail: Detail, cx: &mut Context<Self>) -> MenuRow {
        let items = &self.frame.menu.items;
        let label = tr(detail.kind.label());
        let shown = detail.shown();
        let row_hover = cx.theme().accent;
        let muted = cx.theme().muted_foreground;
        let row = div()
            .id(SharedString::from(format!("menu-detail-{order}")))
            .test_support()
            .flex()
            .flex_col()
            .px_3()
            .py_1()
            .rounded(crate::ui::menu_surface::menu_row_radius(
                self.menu_look(),
                cx,
            ))
            .cursor_pointer()
            .text_color(super::chat_theme::text_menu())
            .hover_highlight(row_hover, cx)
            .menu_key_target(row_key(order), items, cx)
            .role(Role::MenuItem)
            .aria_label(format!("{label}: {shown}"))
            .child(div().text_sm().child(shown))
            .child(div().text_xs().text_color(muted).child(label))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(detail.value.clone()));
                this.set_note(StatusNote::info(tr(keys::Q_OXI_DETAILS_COPIED)));
                this.close_message_menu();
                cx.notify();
            }));
        (order, row.into_any_element())
    }

    /// Whether the selection in `chat_id` may be made into a picture:
    /// a secret chat's never, a protected chat's with the switch that copies
    /// out of it.
    pub(super) fn selection_shootable(&self, chat_id: ChatId) -> bool {
        let prefs = tools::prefs();
        prefs.shot
            && self.session().is_some_and(|session| {
                !session.is_secret_chat(chat_id)
                    && (prefs.copy_protected || !session.chat_has_protected_content(chat_id))
            })
    }

    /// Over the composer while the files of a copied forward load.
    pub(super) fn resend_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        let chat_id = session.open_chat_id()?;
        let job = session.messages.forwards.resends.shown_in(chat_id)?;
        let progress = job.progress(session);
        Some(self.resend_bar_view(job, progress, cx))
    }

    fn resend_bar_view(
        &self,
        job: &Job,
        progress: resend::Progress,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = job.id;
        let label = format!(
            "{} {}/{}",
            tr(keys::Q_OXI_RESEND_LOADING),
            progress.ready,
            progress.total
        );
        div()
            .id("resend-progress")
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_3()
            .py_2()
            .map(|this| super::chrome::bars::notice_corners(this, &self.shape()))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary)
            .child(div().text_sm().truncate().child(label))
            .child(
                Button::new("resend-cancel")
                    .rounded(super::chrome::bars::action_rounding(&self.shape()))
                    .label(tr(keys::CANCEL))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(live) = this.live.as_mut() {
                            live.driver.cancel_resend(id);
                        }
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod tests;
