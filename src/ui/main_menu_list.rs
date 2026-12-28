//! The main menu (the window's top-left button): a solid popover with a
//! filter field, a list of icon and label rows in groups, and the Night
//! Mode switch. Which rows exist, their groups, the filter and the keyboard
//! moves are decided in `oxi::main_menu`; this file draws them from
//! `MainMenuUi` (docs/decisions/main-menu-list.md).
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use super::navigation::NavigationAction;
use super::pressable::{PressableDiv, focus_ring, hover_fill};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use oxi::lang::{Key, keys, tr};
use oxi::main_menu::{ArchiveInMenu, Entry, Step, entries, matches_filter, step};
use oxi::oxi::OxiPrefs;

/// A row's height, and the text in it.
const ROW_HEIGHT: f32 = 34.;
const ROW_TEXT: Pixels = px(13.);
/// Room the window keeps above and below the list: the menu's button, its
/// filter and its switches.
const AROUND_LIST: f32 = 240.;

/// Closed, or open with the row Enter opens (moved with the arrow keys;
/// `None` until an arrow is pressed or the filter has text).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuStage {
    Closed,
    Open { highlight: Option<usize> },
}

impl MenuStage {
    fn highlight(self) -> Option<usize> {
        match self {
            Self::Open { highlight } => highlight,
            Self::Closed => None,
        }
    }
}

pub(crate) struct MainMenuUi {
    pub(super) stage: MenuStage,
    pub(super) filter: Entity<InputState>,
    /// The rows, scrolled in a short window; the highlight stays in view.
    scroll: ScrollHandle,
}

impl MainMenuUi {
    pub(super) fn new(window: &mut Window, cx: &mut Context<OxiApp>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(tr(keys::DLG_FILTER)));
        cx.subscribe_in(
            &filter,
            window,
            |this, state, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    let typed = !state.read(cx).value().trim().is_empty();
                    if let MenuStage::Open { highlight } = &mut this.main_menu.stage {
                        *highlight = typed.then_some(0);
                    }
                    cx.notify();
                }
            },
        )
        .detach();
        Self {
            stage: MenuStage::Closed,
            filter,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The menu closes with the account it was opened on.
impl super::on_screen::Farewell for MainMenuUi {}

/// One line of the menu: an icon, its label and what follows it.
fn menu_line() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_4()
        .w_full()
        .h(px(ROW_HEIGHT))
        .px_3()
        .text_size(ROW_TEXT)
}

fn menu_icon(name: IconName, theme: &Theme) -> Icon {
    Icon::new(name)
        .size(px(20.))
        .flex_none()
        .text_color(theme.muted_foreground)
}

fn icon(entry: Entry) -> IconName {
    match entry {
        Entry::MyProfile => IconName::CircleUser,
        Entry::MyStories => IconName::CircleDashed,
        Entry::EmojiStatus => IconName::Sparkles,
        Entry::NewGroup => IconName::UserPlus,
        Entry::NewChannel => IconName::RadioTower,
        Entry::Contacts => IconName::User,
        Entry::Calls => IconName::Phone,
        Entry::Communities => IconName::Network,
        Entry::MyGroups => IconName::Users,
        Entry::MyChannels => IconName::Megaphone,
        Entry::Downloads => IconName::Download,
        Entry::Archive => IconName::Archive,
        Entry::ArchiveToList => IconName::ArchiveRestore,
        Entry::MarkRead => IconName::CheckCheck,
        Entry::Accounts => IconName::ContactRound,
        Entry::Settings => IconName::Settings,
    }
}

fn action(entry: Entry) -> NavigationAction {
    match entry {
        Entry::MyProfile => NavigationAction::MyProfile,
        Entry::MyStories => NavigationAction::MyStories,
        Entry::EmojiStatus => NavigationAction::EmojiStatus,
        Entry::NewGroup => NavigationAction::Group,
        Entry::NewChannel => NavigationAction::Channel,
        Entry::Contacts => NavigationAction::Contacts,
        Entry::Calls => NavigationAction::Calls,
        Entry::Communities => NavigationAction::Communities,
        Entry::MyGroups => NavigationAction::MyGroups,
        Entry::MyChannels => NavigationAction::MyChannels,
        Entry::Downloads => NavigationAction::Downloads,
        Entry::Archive => NavigationAction::Archive,
        Entry::ArchiveToList => NavigationAction::ArchiveToList,
        Entry::MarkRead => NavigationAction::MarkRead,
        Entry::Accounts => NavigationAction::Accounts,
        Entry::Settings => NavigationAction::Settings,
    }
}

impl OxiApp {
    pub(in crate::ui) fn main_menu_label(&self, entry: Entry) -> &'static str {
        match entry {
            Entry::MyProfile => tr(keys::MENU_MY_PROFILE),
            Entry::MyStories => tr(keys::MENU_MY_STORIES),
            Entry::EmojiStatus => self.emoji_status_menu_label(),
            Entry::NewGroup => tr(keys::CREATE_GROUP_TITLE),
            Entry::NewChannel => tr(keys::CREATE_CHANNEL_TITLE),
            Entry::Contacts => tr(keys::MENU_CONTACTS),
            Entry::Calls => tr(keys::MENU_CALLS),
            Entry::Communities => tr(keys::Q_NAVIGATION_COMMUNITIES),
            Entry::MyGroups => tr(keys::MENU_MY_GROUPS),
            Entry::MyChannels => tr(keys::MENU_MY_CHANNELS),
            Entry::Downloads => tr(keys::DOWNLOADS_SECTION),
            Entry::Archive => tr(keys::ARCHIVED_NAME),
            Entry::ArchiveToList => tr(keys::CONTEXT_ARCHIVE_TO_LIST),
            Entry::MarkRead => tr(keys::CONTEXT_MARK_READ_ALL),
            Entry::Accounts => tr(keys::Q_NAVIGATION_ACCOUNTS),
            Entry::Settings => tr(keys::MENU_SETTINGS),
        }
    }

    /// The rows the filter leaves, in order.
    fn main_menu_rows(&self, cx: &App) -> Vec<Entry> {
        let archive = ArchiveInMenu::of(
            self.session().is_some_and(|s| s.has_archived_chats()),
            self.appearance.archive_in_main_menu,
        );
        let query = self.main_menu.filter.read(cx).value().to_string();
        let look = oxi::oxi::look::current();
        entries(archive)
            .into_iter()
            .filter(|e| look.shows_entry(*e))
            .filter(|e| matches_filter(self.main_menu_label(*e), &query))
            .collect()
    }

    /// True while the main menu is open.
    pub(in crate::ui) fn main_menu_showing(&self) -> bool {
        matches!(self.main_menu.stage, MenuStage::Open { .. })
    }

    pub(in crate::ui) fn set_main_menu_open(
        &mut self,
        open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.main_menu.stage, MenuStage::Open { .. }) == open {
            return;
        }
        self.main_menu.stage = if open {
            MenuStage::Open { highlight: None }
        } else {
            MenuStage::Closed
        };
        if open {
            self.main_menu
                .filter
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        cx.notify();
    }

    fn activate_main_menu(&mut self, entry: Entry, window: &mut Window, cx: &mut Context<Self>) {
        self.set_main_menu_open(false, window, cx);
        self.navigate(action(entry), window, cx);
    }

    fn main_menu_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let move_to = match event.keystroke.key.as_str() {
            "up" => Some(Step::Up),
            "down" => Some(Step::Down),
            "enter" => None,
            _ => return,
        };
        let rows = self.main_menu_rows(cx);
        match move_to {
            Some(dir) => {
                if let MenuStage::Open { highlight } = &mut self.main_menu.stage {
                    *highlight = step(*highlight, dir, rows.len());
                    if let Some(row) = *highlight {
                        self.main_menu.scroll.scroll_to_item(row);
                    }
                }
                cx.notify();
            }
            None => {
                let Some(entry) = self
                    .main_menu
                    .stage
                    .highlight()
                    .and_then(|i| rows.get(i).copied())
                else {
                    return;
                };
                self.activate_main_menu(entry, window, cx);
            }
        }
        cx.stop_propagation();
    }

    /// The main menu's button. It fills its corner of the column: the
    /// folders' column across, or from the list's edge to the search field.
    pub(super) fn main_navigation_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let m = self.shape();
        let (above, field, below) = self.search_line();
        let rail = self.folder_rail_active();
        let width = if rail {
            self.folder_rail_width()
        } else {
            m.sidebar_side_padding + m.controls.icon_button() + 4.
        };
        let view = cx.entity().downgrade();
        let content_view = view.clone();
        let focus = self.main_menu.filter.focus_handle(cx);
        let popover = Popover::new("main-menu-popover")
            .open(matches!(self.main_menu.stage, MenuStage::Open { .. }))
            .on_open_change(move |open, window, cx| {
                let open = *open;
                let _ = view.update(cx, |this, cx| this.set_main_menu_open(open, window, cx));
            })
            .track_focus(&focus)
            // Solid in every look: rows of a chat list showing through the
            // menu's own rows read as one jumble.
            .bg(cx.theme().popover)
            .p_2()
            .w(rems(16.5))
            .trigger(
                Button::new("main-menu")
                    .icon(IconName::Menu)
                    .ghost()
                    .with_size(self.control_size())
                    .w(px(width))
                    .h(px(above + field + below))
                    .pt(px(above))
                    .pb(px(below))
                    .tooltip(if self.other_accounts_unread().is_some() {
                        tr(keys::Q_CHATLIST_OTHER_ACCOUNTS_UNREAD)
                    } else {
                        tr(keys::MAIN_MENU)
                    })
                    .accessibility_label(tr(keys::MAIN_MENU)),
            )
            .content(move |_, window, cx| {
                content_view
                    .update(cx, |this, cx| this.main_menu_panel(window, cx))
                    .unwrap_or_else(|_| div().into_any_element())
            })
            .into_any_element();
        div()
            .relative()
            .flex_none()
            .when(!rail, |this| {
                this.ml(px(-m.sidebar_side_padding))
                    .mr(px(-4.))
                    .mt(px(-above))
                    .mb(px(-below))
            })
            .child(popover)
            .children(self.other_accounts_dot(
                (width - m.controls.icon_button()) / 2.,
                above + (field - m.controls.icon_button()) / 2.,
                cx,
            ))
            .into_any_element()
    }

    fn main_menu_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.main_menu_rows(cx);
        let highlight = self.main_menu.stage.highlight();
        let body = if rows.is_empty() {
            div()
                .py_6()
                .flex()
                .justify_center()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(tr(keys::Q_MEDIA_NO_RESULTS))
                .into_any_element()
        } else {
            let room = (window.viewport_size().height - px(AROUND_LIST)).max(px(3. * ROW_HEIGHT));
            let mut list = div()
                .id("main-menu-list")
                .flex()
                .flex_col()
                .max_h(room)
                .overflow_y_scroll()
                .track_scroll(&self.main_menu.scroll);
            let mut above: Option<Entry> = None;
            for (i, entry) in rows.iter().copied().enumerate() {
                let new_group = above.is_some_and(|above| above.group() != entry.group());
                above = Some(entry);
                // One child per entry, so the scroll handle counts entries.
                list = list.child(
                    div()
                        .flex_none()
                        .when(new_group, |this| {
                            this.child(div().my_1().h_px().bg(cx.theme().border))
                        })
                        .child(self.main_menu_row(entry, highlight == Some(i), cx)),
                );
            }
            list.into_any_element()
        };
        let look = oxi::oxi::look::current();
        div()
            .id("main-menu-panel")
            .flex()
            .flex_col()
            .gap_1()
            .capture_key_down(cx.listener(|this, event, window, cx| {
                this.main_menu_key(event, window, cx);
            }))
            .child(
                div()
                    .pb_1()
                    .child(crate::ui::chrome::list_parts::search_input(
                        Input::new(&self.main_menu.filter)
                            .prefix(Icon::new(IconName::Search))
                            .cleanable(true)
                            .with_size(self.control_size())
                            // Always focused while the menu shows: the caret says so.
                            .focus_bordered(false),
                        self.shape().search_height,
                        &self.shape(),
                        cx.theme(),
                    )),
            )
            .child(body)
            .when(look.shows_a_switch(), |this| {
                this.child(div().h_px().bg(cx.theme().border))
            })
            .when(look.shows_night_mode(), |this| {
                this.child(self.night_mode_row(cx))
            })
            .when(look.shows_ghost_mode(), |this| {
                this.child(self.oxi_switch(
                    "main-menu-ghost",
                    IconName::EyeOff,
                    keys::Q_OXI_GHOST,
                    self.oxi_prefs().ghost,
                    |prefs, on| prefs.ghost = on,
                    cx,
                ))
            })
            .when(look.show_streamer_mode, |this| {
                this.child(self.oxi_switch(
                    "main-menu-streamer",
                    IconName::ScreenShareOff,
                    keys::Q_OXI_STREAMER_MODE,
                    self.oxi_prefs().streamer,
                    |prefs, on| prefs.streamer = on,
                    cx,
                ))
            })
            .into_any_element()
    }

    fn main_menu_row(&self, entry: Entry, highlighted: bool, cx: &mut Context<Self>) -> AnyElement {
        let label = self.main_menu_label(entry);
        let theme = cx.theme();
        let badge = match entry {
            Entry::Accounts => self
                .other_accounts_unread()
                .map(|unread| super::background_accounts::chrome::accounts_unread_pill(unread, cx)),
            _ => None,
        };
        let ring = focus_ring(theme);
        let over = hover_fill(theme);
        menu_line()
            .id(("main-menu-row", entry as usize))
            .test_support()
            .rounded(theme.radius)
            .cursor_pointer()
            .role(gpui_kit::Role::Button)
            .aria_label(label)
            .tab_index(0)
            .pressable(theme)
            .when(highlighted, |row| row.bg(over).shadow(vec![ring]))
            .child(menu_icon(icon(entry), theme))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .children(badge)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.activate_main_menu(entry, window, cx);
            }))
            .into_any_element()
    }

    /// Night Mode stays a switch under the list: it changes a state the
    /// window shows at once, so the menu stays open to show it.
    fn night_mode_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let label = tr(keys::MENU_NIGHT_MODE);
        let theme = cx.theme();
        menu_line()
            .id("main-menu-night-mode")
            .child(menu_icon(IconName::Moon, theme))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(
                Switch::new("main-menu-night-switch")
                    .checked(self.night_mode_on())
                    .accessibility_label(label)
                    .on_click(cx.listener(|this, _: &bool, window, cx| {
                        this.navigate(NavigationAction::NightMode, window, cx);
                    })),
            )
            .into_any_element()
    }

    /// Ghost and streamer mode are switched here too: whoever uses them
    /// turns them on and off during the day.
    fn oxi_switch(
        &self,
        id: &'static str,
        icon: IconName,
        label: Key,
        on: bool,
        set: fn(&mut OxiPrefs, bool),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = tr(label);
        let theme = cx.theme();
        menu_line()
            .id((id, 0usize))
            .child(menu_icon(icon, theme))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(
                Switch::new((id, 1usize))
                    .checked(on)
                    .accessibility_label(label)
                    .on_click(cx.listener(move |this, &on: &bool, _, cx| {
                        this.set_oxi_prefs(cx, |prefs| set(prefs, on));
                    })),
            )
            .into_any_element()
    }
}
