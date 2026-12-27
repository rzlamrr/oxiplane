//! What stands above the chat list. The chats start with their search
//! field: with the folders on the left the main menu button heads that
//! column and the proxy and lock buttons are at its foot, so the list has no
//! row of buttons of its own; with the folders on top the same buttons sit
//! on the search field's line. The pages opened from the main menu
//! (Contacts, Calls, the archive) have a title row with the way back
//! (docs/decisions/calm-chat-list.md).

use super::*;
use crate::ui::chat_list_state::SidebarTab;
use crate::ui::folder_tabs::RAIL_FOOT_CELL;
use crate::ui::wide_button::WideButton;
use gpui_kit::assets::IconName;

/// A page over the chat list that is not a folder of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ListPage {
    Contacts,
    Calls,
    Archive,
}

impl ListPage {
    /// The page `tab` and `filter` show, `None` for the chats themselves.
    fn of(tab: SidebarTab, filter: ChatListFilter) -> Option<Self> {
        match (tab, filter) {
            (SidebarTab::Contacts, _) => Some(Self::Contacts),
            (SidebarTab::Calls, _) => Some(Self::Calls),
            (SidebarTab::Chats, ChatListFilter::Archived) => Some(Self::Archive),
            (SidebarTab::Chats, _) => None,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Contacts => tr(keys::MENU_CONTACTS),
            Self::Calls => tr(keys::MENU_CALLS),
            Self::Archive => tr(keys::ARCHIVED_NAME),
        }
    }
}

impl OxiApp {
    /// The row above the list, when what it shows needs one.
    pub(super) fn sidebar_header(
        &self,
        mode: PaneMode,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let row = div()
            .id("sidebar-header")
            .flex()
            .items_center()
            .gap_1()
            .w_full()
            .min_w_0();
        let title = |label: &'static str| {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_semibold()
                .child(label)
        };
        if mode != PaneMode::Ready {
            return Some(
                row.child(title(tr(keys::RECENT_CHATS)))
                    .children(self.proxy_shield_button(cx))
                    .into_any_element(),
            );
        }
        let page = ListPage::of(self.chat_list.tab, self.chat_list.view.filter());
        // The buttons are here only where no search field carries them.
        let buttons = !self.folder_rail_active() && !self.list_has_search_field();
        if page.is_none() && !buttons {
            return None;
        }
        Some(
            row.when(buttons, |this| {
                this.child(div().flex_none().child(self.main_navigation_menu(cx)))
            })
            .map(|this| match page {
                Some(page) => this
                    .child(self.list_page_back_button(cx))
                    .child(title(page.title())),
                None => this.child(title(tr(keys::Q_NEWSFEED_TITLE))),
            })
            .when(buttons, |this| {
                this.children(self.header_status_buttons(cx))
            })
            .into_any_element(),
        )
    }

    /// Whether the list shown starts with the chat search field.
    fn list_has_search_field(&self) -> bool {
        self.chat_list.tab == SidebarTab::Chats && !self.newsfeed.is_open()
    }

    /// The proxy shield and the lock, each only while its feature is used.
    pub(in crate::ui) fn header_status_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let lock = self.account.passcode.enabled.then(|| self.lock_button(cx));
        let rail = self
            .folder_rail_active()
            .then(|| px(self.folder_rail_width()));
        let edge = self.shape().controls.icon_button();
        let (_, field, _) = self.search_line();
        self.proxy_shield_button(cx)
            .into_iter()
            .chain(lock)
            .map(|button| {
                match rail {
                    Some(width) => button.w(width).h(px(RAIL_FOOT_CELL)),
                    // Half the row's gap each way, and the field's height.
                    None => button.reach(edge, 2., (field - edge).max(0.) / 2.),
                }
                .flex_none()
                .into_any_element()
            })
            .collect()
    }

    /// The search field's line: with the folders on top the main menu is
    /// before the field and the status buttons are after it.
    pub(super) fn search_field_line(
        &self,
        field: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.folder_rail_active() {
            return field.into_any_element();
        }
        div()
            .flex()
            .items_center()
            .gap_1()
            .w_full()
            .min_w_0()
            .child(div().flex_none().child(self.main_navigation_menu(cx)))
            .child(div().flex_1().min_w_0().child(field))
            .children(self.header_status_buttons(cx))
            .into_any_element()
    }

    /// Back from a page to the chats.
    fn list_page_back_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let m = self.shape();
        let (above, field, below) = self.search_line();
        let y = (field - m.controls.icon_button()).max(0.) / 2.;
        // The main menu fills the gap where it leads the line.
        let left = if self.folder_rail_active() {
            m.sidebar_side_padding
        } else {
            0.
        };
        Button::new("list-page-back")
            .icon(IconName::ArrowLeft)
            .room(m.controls.icon_button(), [above + y, 4., below + y, left])
            .ghost()
            .with_size(self.control_size())
            .tooltip(tr(keys::Q_SETTINGS_BACK_TO_CHATS))
            .accessibility_label(tr(keys::Q_SETTINGS_BACK_TO_CHATS))
            .on_click(cx.listener(|this, _, _, cx| {
                match ListPage::of(this.chat_list.tab, this.chat_list.view.filter()) {
                    Some(ListPage::Archive) => this.open_folder_tab(None, cx),
                    _ => this.open_chats_tab(cx),
                }
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::{ChatListFilter, ListPage, SidebarTab};

    #[test]
    fn a_page_opened_from_the_menu_has_a_way_back() {
        let page = ListPage::of;
        assert_eq!(page(SidebarTab::Chats, ChatListFilter::All), None);
        assert_eq!(page(SidebarTab::Chats, ChatListFilter::Unread), None);
        assert_eq!(
            page(SidebarTab::Chats, ChatListFilter::Archived),
            Some(ListPage::Archive)
        );
        // Contacts opened over the archive is Contacts.
        assert_eq!(
            page(SidebarTab::Contacts, ChatListFilter::Archived),
            Some(ListPage::Contacts)
        );
        assert_eq!(
            page(SidebarTab::Calls, ChatListFilter::All),
            Some(ListPage::Calls)
        );
    }
}
