//! Oxi's entries of the open chat's menu: the first message, the channel a
//! group discusses, the deleted messages kept from the chat, and deleting
//! everything the user wrote in a group.
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use super::folder_share::{chat_title, finish_dialog};
use super::message_text::format_unix_date_time;
use super::search_ui::chat_search_jump_note;
use super::shell::{DialogKind, OxiShell};
use super::status_note::StatusNote;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::{ActiveTheme, StyledExt as _};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use oxi::ids::{ChatId, MessageId};
use oxi::lang::{keys, tr, tr_with};
use oxi::oxi::kept::editable_text;
use oxi::state::{HistoryMessage, Session};
use oxi::telegram::envelope::effective_content;

/// Rows the box draws; the menu's list can hold thousands.
const SHOWN: usize = 200;

/// The box with the deleted messages kept from the chat on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum KeptBox {
    List,
    /// "Remove all" was pressed.
    AskRemove,
}

struct KeptRow {
    id: MessageId,
    sender: String,
    dates: String,
    text: String,
}

fn kept_row(session: &Session, message: &HistoryMessage) -> KeptRow {
    let content = effective_content(&message.content, message.ephemeral.as_ref());
    let date = |at: i32| format_unix_date_time(i64::from(at));
    KeptRow {
        id: message.id,
        sender: message
            .sender
            .map(|sender| session.sender_label(sender))
            .unwrap_or_default(),
        dates: tr_with(
            keys::Q_OXI_KEPT_DATES,
            &[
                ("sent", &date(message.date)),
                ("deleted", &date(message.extras.deleted_at)),
            ],
        ),
        text: editable_text(content).unwrap_or_else(|| content.preview()),
    }
}

impl OxiApp {
    pub(super) fn jump_to_beginning(&mut self, cx: &mut Context<Self>) {
        self.leave_pinned_view();
        let note = if let Some(live) = self.live.as_mut() {
            match live.driver.jump_to_beginning() {
                Ok(_) => chat_search_jump_note(&live.driver.session),
                Err(_) => StatusNote::error(tr(keys::Q_CHAT_COULD_NOT_JUMP_TO_MESSAGE)),
            }
        } else if let Some(session) = self.demo_session.as_mut() {
            session.begin_date_jump(
                oxi::state::FIRST_MESSAGE_ID,
                oxi::state::DateJumpMode::Oldest,
            );
            chat_search_jump_note(session)
        } else {
            return;
        };
        self.set_note(note);
        cx.notify();
    }

    pub(super) fn open_discussed_channel(
        &mut self,
        chat_id: ChatId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(channel) = self
            .session()
            .and_then(|session| session.discussed_channel_id(chat_id))
        {
            self.select_listed_chat(ChatId(channel), window, cx);
        }
    }

    pub(super) fn open_kept_box(&mut self, cx: &mut Context<Self>) {
        self.chat_ui.kept_box = Some(KeptBox::List);
        cx.notify();
    }

    fn close_kept_box(&mut self, cx: &mut Context<Self>) {
        self.chat_ui.kept_box = None;
        cx.notify();
    }

    /// Everything the box lists goes, not only what it draws.
    fn remove_kept_messages(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.oxi_session_mut()
            && let Some(chat_id) = session.open_chat_id()
        {
            let ids: Vec<MessageId> = session
                .kept_messages(chat_id)
                .iter()
                .map(|message| message.id)
                .collect();
            session.forget_kept_messages(chat_id, &ids);
        }
        self.close_kept_box(cx);
    }

    /// "Delete my messages": asks first. While it runs, the entry stops it.
    pub(super) fn delete_or_stop_own_messages(
        &mut self,
        chat_id: ChatId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(session) = self.oxi_session_mut()
            && session.deletes_own_messages(chat_id)
        {
            session.stop_deleting_own_messages(chat_id);
            cx.notify();
            return;
        }
        let group = chat_title(self.session(), chat_id.0);
        let text = tr_with(keys::Q_OXI_OWN_ASK, &[("group", &group)]);
        let app = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let app = app.clone();
            alert
                .description(text.clone())
                .ok_text(tr(keys::BOX_DELETE))
                .cancel_text(tr(keys::CANCEL))
                .show_cancel(true)
                .on_ok(move |_, _, cx| {
                    let _ = app.update(cx, |this, cx| this.delete_own_messages(chat_id, cx));
                    true
                })
        });
    }

    fn delete_own_messages(&mut self, chat_id: ChatId, cx: &mut Context<Self>) {
        let note = match self.live.as_mut() {
            Some(live) => match live.driver.delete_own_messages(chat_id) {
                Ok(()) => StatusNote::info(tr(keys::Q_OXI_OWN_DELETING)),
                Err(_) => StatusNote::error(tr(keys::Q_PEOPLE_ACTION_FAILED)),
            },
            None => StatusNote::info(tr(keys::Q_PEOPLE_CHAT_ACTIONS_NEED_A_LIVE)),
        };
        self.set_note(note);
        cx.notify();
    }

    fn kept_row_button(&self, row: KeptRow, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, hover) = (theme.muted_foreground, theme.accent);
        let id = row.id;
        div()
            .id(SharedString::from(format!("kept-message-{}", id.0)))
            .test_support()
            .tab_index(0)
            .role(Role::Button)
            .aria_label(format!("{}: {}", row.sender, row.text))
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_2()
            .rounded(theme.radius)
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .focus_visible(move |style| style.bg(hover))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .gap_x_2()
                    .child(div().text_sm().font_semibold().child(row.sender))
                    .child(div().text_xs().text_color(muted).child(row.dates)),
            )
            .child(div().text_sm().line_clamp(4).child(row.text))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.close_kept_box(cx);
                this.close_kit_dialog_if_done(DialogKind::KeptMessages, window, cx);
                this.jump_to_message_from_outside(id, cx);
            }))
            .into_any_element()
    }

    fn kept_list(&self, cx: &mut Context<Self>) -> (AnyElement, bool) {
        let (rows, total) = self
            .session()
            .and_then(|session| Some((session, session.open_chat_id()?)))
            .map(|(session, chat_id)| {
                let kept = session.kept_messages(chat_id);
                let rows: Vec<KeptRow> = kept
                    .iter()
                    .take(SHOWN)
                    .map(|message| kept_row(session, message))
                    .collect();
                (rows, kept.len())
            })
            .unwrap_or_default();
        let muted = cx.theme().muted_foreground;
        let any = total > 0;
        let body = div()
            .debug_selector(|| "kept-messages".into())
            .flex()
            .flex_col()
            .gap_1()
            .children(rows.into_iter().map(|row| self.kept_row_button(row, cx)))
            .when(total > SHOWN, |list| {
                list.child(div().px_3().text_xs().text_color(muted).child(tr_with(
                    keys::Q_OXI_KEPT_NEWEST,
                    &[("count", &SHOWN.to_string())],
                )))
            });
        (body.into_any_element(), any)
    }

    fn build_kept_dialog(
        app: &Entity<OxiApp>,
        shell: &Entity<OxiShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            OxiShell::on_close_kind(app, shell, DialogKind::KeptMessages, |this, _, cx| {
                this.close_kept_box(cx);
            });
        app.update(cx, |this, cx| {
            let footer = div().flex().justify_end().gap_2();
            if this.chat_ui.kept_box == Some(KeptBox::AskRemove) {
                let footer = footer
                    .child(
                        Button::new("kept-remove-cancel")
                            .ghost()
                            .label(tr(keys::CANCEL))
                            .on_click(cx.listener(|this, _, _, cx| this.open_kept_box(cx))),
                    )
                    .child(
                        Button::new("kept-remove-confirm")
                            .danger()
                            .label(tr(keys::Q_OXI_KEPT_CLEAR))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.remove_kept_messages(cx);
                                this.close_kit_dialog_if_done(DialogKind::KeptMessages, window, cx);
                            })),
                    );
                return finish_dialog(
                    dialog,
                    tr(keys::Q_OXI_KEPT_CLEAR_TITLE).to_string(),
                    div()
                        .text_sm()
                        .child(tr(keys::Q_OXI_KEPT_CLEAR_TEXT))
                        .into_any_element(),
                    Some(footer.into_any_element()),
                    on_close,
                );
            }
            let (body, any) = this.kept_list(cx);
            let footer = any.then(|| {
                footer
                    .child(
                        Button::new("kept-remove-all")
                            .ghost()
                            .label(tr(keys::Q_OXI_KEPT_CLEAR))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.chat_ui.kept_box = Some(KeptBox::AskRemove);
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            });
            finish_dialog(
                dialog,
                tr(keys::ADMIN_LOG_FILTER_MESSAGES_DELETED).to_string(),
                body,
                footer,
                on_close,
            )
        })
    }
}

super::shell::register_dialogs! {
    /// The deleted messages kept from the open chat.
    KeptMessages => DialogSpec::new(
        3955,
        |app| app.chat_ui.kept_box.is_some(),
        OxiApp::build_kept_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_kept_box(cx)),
}
