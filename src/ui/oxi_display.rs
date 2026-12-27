//! The display options in the interface (`oxi::display`): changing them, the
//! faint deleted messages, an admin's buttons in the header, the counts in a post's footer and the folder that
//! stands in for a hidden "All chats".
#![deny(clippy::indexing_slicing)]

use super::app::{ChatListFilter, OxiApp};
use super::dialogs::group_admin_settings::GroupSettingsView;
use super::wide_button::{HEADER_CELL, WideButton as _};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::*;
use oxi::ids::ChatId;
use oxi::lang::{keys, tr};
use oxi::oxi::display::{self, DisplayPrefs};
use oxi::state::HistoryMessage;
use oxi::telegram::envelope::ChatKind;

/// How visible a faded message stays.
pub(super) const FADED: f32 = 0.55;

/// The narrowest pane whose header still has room for an admin's buttons.
const ADMIN_BUTTONS_FROM: f32 = 640.;

/// Whether `message` is a kept copy the user wants drawn faint.
pub(super) fn faded(message: &HistoryMessage) -> bool {
    message.is_deleted() && display::current().fade_deleted
}

/// A count of a post's footer behind its icon: views or forwards.
pub(super) fn footer_count(
    id: &'static str,
    label: SharedString,
    icon: IconName,
    count: i32,
    alpha: f32,
) -> AnyElement {
    div()
        .id(id)
        .role(Role::Label)
        .aria_label(label)
        .flex()
        .items_center()
        .gap_0p5()
        .opacity(alpha)
        .child(Icon::new(icon).with_size(px(12.)))
        .child(super::statistics::format_view_count(count))
        .into_any_element()
}

impl OxiApp {
    /// The single funnel for the display options: change, persist, lay the
    /// open chats out again and count the badges anew.
    pub(in crate::ui) fn set_display_prefs(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut DisplayPrefs),
    ) {
        let before = display::current();
        let mut prefs = before;
        change(&mut prefs);
        if prefs == before {
            return;
        }
        display::set(prefs);
        display::save(&Self::appearance_paths(), &prefs);
        // The tray reads the count as it wakes.
        oxi::icon_badge::invalidate_icon_badge();
        // Settings is the main window's, and its events can arrive while
        // another window's state is in place.
        self.in_window_scope(None, cx, |app, cx| app.appearance_layout_changed(cx));
        cx.notify();
    }

    /// Recent actions and Administrators for the header of `chat_id`: none
    /// unless one runs the channel or supergroup, or where a narrow pane
    /// needs the room for the title.
    pub(super) fn admin_buttons(&self, chat_id: ChatId, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let runs_it = display::current().admin_buttons
            && self.history.pane_width.get() >= ADMIN_BUTTONS_FROM
            && self.session().is_some_and(|session| {
                session.chat_can_view_event_log(chat_id)
                    && session
                        .chats
                        .get(&chat_id.0)
                        .is_some_and(|chat| matches!(chat.kind, ChatKind::Supergroup { .. }))
            });
        if !runs_it {
            return Vec::new();
        }
        let button = |id: &'static str, icon: IconName, label: SharedString| {
            Button::new(id)
                .icon(icon)
                .ghost()
                .bar_cell(HEADER_CELL)
                .tooltip(label.clone())
                .accessibility_label(label)
        };
        vec![
            button(
                "chat-recent-actions",
                IconName::ListClock,
                tr(keys::MANAGE_PEER_RECENT_ACTIONS).into(),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.ensure_event_log_search(chat_id, window, cx);
                this.open_group_settings_view(chat_id, GroupSettingsView::RecentActions, cx);
            }))
            .into_any_element(),
            button(
                "chat-administrators",
                IconName::ShieldCheck,
                tr(keys::MANAGE_PEER_ADMINISTRATORS).into(),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_group_settings_view(chat_id, GroupSettingsView::Administrators, cx);
            }))
            .into_any_element(),
        ]
    }

    /// The folder shown where "All chats" would be: the first one, while the
    /// tab of all chats is hidden. None without folders, which keep the tab.
    pub(super) fn folder_for_all_chats(&self) -> Option<i32> {
        if display::current().all_chats_tab {
            return None;
        }
        let folders = &self.session()?.chat_list.chat_folders;
        folders.first().map(|folder| folder.id)
    }

    /// All chats came up though its tab is hidden (at startup, or after a
    /// community's chats): the first folder opens instead.
    pub(super) fn leave_hidden_all_chats(&mut self, cx: &mut Context<Self>) {
        let view = self.chat_list.view;
        if view.filter() == ChatListFilter::All
            && view.folder().is_none()
            && let Some(folder) = self.folder_for_all_chats()
        {
            self.open_folder_tab(Some(folder), cx);
        }
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "oxi_display_tests.rs"]
mod tests;
