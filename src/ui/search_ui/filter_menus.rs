//! The narrowing of a typed search as menu buttons in one row, the way
//! tdesktop puts its chat-type filter behind a popup on the results bar:
//! chat type and archive, the community, and the date window. They used to
//! be labelled rows of chips that pushed the results half-way down the
//! sidebar.
#![deny(clippy::indexing_slicing)]

use super::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use oxi::lang::{keys, tr};
use oxi::search_filters::GlobalSearchFilters;

impl OxiApp {
    /// A menu button with an outline, which fills once it narrows the
    /// search.
    fn filter_menu_button(&self, id: &'static str, label: SharedString, narrowed: bool) -> Button {
        let button = Button::new(id)
            .label(label)
            .with_size(self.control_size())
            .rounded(crate::ui::chrome::bars::action_rounding(&self.shape()))
            .max_w_full()
            .dropdown_caret(true)
            .aria_has_popup(gpui_kit::accesskit::HasPopup::Menu);
        if narrowed {
            button.secondary()
        } else {
            button.outline()
        }
    }

    fn edit_search_filters(
        owner: &WeakEntity<OxiApp>,
        edit: impl Fn(&mut GlobalSearchFilters) + 'static,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let owner = owner.clone();
        move |_, window, cx| {
            let _ = owner.update(cx, |this, cx| {
                if this.sidebar_overlay_blocked(window, cx) {
                    return;
                }
                let mut next = this
                    .session()
                    .map(|s| s.search.search.filters)
                    .unwrap_or_default();
                edit(&mut next);
                this.set_search_filters(next, cx);
            });
        }
    }

    /// "All chats ▾": the chat type (where the tab has one; Channels is a
    /// tab of its own) and From archive, tdesktop's menu.
    pub(super) fn search_type_menu(
        &self,
        filters: GlobalSearchFilters,
        tab: SearchTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let label = if filters.archived && filters.chat_type() == SearchChatType::All {
            tr(keys::SEARCH_FILTER_FROM_ARCHIVE)
        } else {
            filters.chat_type().label()
        };
        let narrowed = filters.archived || filters.chat_type() != SearchChatType::All;
        let owner = cx.entity().downgrade();
        self.filter_menu_button("search-filter-type", label.into(), narrowed)
            .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                menu = menu.item(
                    PopupMenuItem::new(tr(keys::SEARCH_FILTER_FROM_ARCHIVE))
                        .checked(filters.archived)
                        .on_click(Self::edit_search_filters(&owner, |f| {
                            f.archived = !f.archived
                        })),
                );
                if tab.has_chat_type() {
                    menu = menu.separator();
                    for kind in SearchChatType::ALL
                        .into_iter()
                        .filter(|kind| *kind != SearchChatType::Channels)
                    {
                        menu = menu.item(
                            PopupMenuItem::new(kind.label())
                                .checked(filters.chat_type() == kind)
                                .on_click(Self::edit_search_filters(&owner, move |f| {
                                    *f = f.with_chat_type(kind)
                                })),
                        );
                    }
                }
                menu
            })
    }

    /// "Community ▾": the messages of one community's chats
    /// (`searchMessagesChatTypeFilterCommunity`). None while the account is
    /// in no community.
    pub(super) fn search_community_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        let selected = session.search.search.community_filter;
        let mut communities: Vec<(i64, SharedString)> = session
            .groups
            .communities
            .iter()
            .filter(|(_, community)| community.have_access)
            .map(|(id, community)| (*id, community.name.clone().into()))
            .collect();
        if communities.is_empty() {
            return None;
        }
        communities.sort_by_key(|(_, name)| name.to_lowercase());
        let label = selected
            .and_then(|id| communities.iter().find(|(other, _)| *other == id))
            .map_or_else(
                || SharedString::from(tr(keys::Q_CHATLIST_COMMUNITY)),
                |(_, name)| name.clone(),
            );
        let owner = cx.entity().downgrade();
        let pick = move |community: Option<i64>| {
            let owner = owner.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                let _ = owner.update(cx, |this, cx| {
                    if !this.sidebar_overlay_blocked(window, cx) {
                        this.set_search_community_filter(community, cx);
                    }
                });
            }
        };
        Some(
            self.filter_menu_button("search-filter-community", label, selected.is_some())
                .dropdown_menu(move |menu: PopupMenu, _, _| {
                    let menu = menu.scrollable(true).max_h(px(360.)).item(
                        PopupMenuItem::new(tr(keys::SEARCH_FILTER_ALL))
                            .checked(selected.is_none())
                            .on_click(pick(None)),
                    );
                    communities
                        .iter()
                        .fold(menu.separator(), |menu, (id, name)| {
                            menu.item(
                                PopupMenuItem::new(name.clone())
                                    .checked(selected == Some(*id))
                                    .on_click(pick(Some(*id))),
                            )
                        })
                })
                .into_any_element(),
        )
    }

    /// "Any time ▾": the date window of `searchMessages`.
    pub(super) fn search_date_menu(
        &self,
        filters: GlobalSearchFilters,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let owner = cx.entity().downgrade();
        let narrowed = filters.date != SearchDateRange::default();
        self.filter_menu_button("search-filter-date", filters.date.label().into(), narrowed)
            .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                for range in SearchDateRange::ALL {
                    menu = menu.item(
                        PopupMenuItem::new(range.label())
                            .checked(filters.date == range)
                            .on_click(Self::edit_search_filters(&owner, move |f| f.date = range)),
                    );
                }
                menu
            })
    }
}
