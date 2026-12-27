//! The look options in the window (gpui-kit's test support needs the
//! `demo-capture` feature).
use super::{Mark, avatar_radius, mark_width, mono_font, small_bottom};
use crate::ui::app::OxiApp;
use crate::ui::appearance::own_appearance_prefs;
use crate::ui::chat_row::PhotoShape;
use crate::ui::demos::reaction_fixtures::seed_reaction_options;
use crate::ui::keybindings::bind_keys;
use crate::ui::menu_states::MessageMenuState;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::OxiShell;
use crate::ui::synthetic::BubbleLook;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, ElementId, Entity, Modifiers, TestAppContext, VisualTestContext, point, px, size,
};
use oxi::ids::{ChatId, MessageId};
use oxi::main_menu::Entry;
use oxi::oxi::look::{
    AVATAR_CORNERS_MAX, ComposerButton, LookOptions, MARK_MAX_CHARS, MarkStyle, MenuVisibility,
    current, load,
};
use oxi::settings_catalog::Page;

const CHAT: ChatId = crate::ui::message_menu_ui::origin_rows::TIMES_CHAT;
const MESSAGE: MessageId = MessageId(71);
const FORWARD_CHAT: ChatId = crate::ui::message_menu_ui::origin_rows::FORWARD_CHAT;

struct Ui {
    app: Entity<OxiApp>,
    cx: VisualTestContext,
}

impl Ui {
    fn new(cx: &mut TestAppContext) -> Self {
        oxi::settings::use_isolated_app_root(oxi::scratch::process_dir("oxi-look-ui"));
        cx.update(gpui_kit::init);
        cx.update(bind_keys);
        let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let slot_in = slot.clone();
        // Tall enough for the whole Oxi page.
        let handle = cx.open_window(size(px(1100.), px(5600.)), move |window, cx| {
            let demo = ScreenshotDemo::named("ready-origin-menus");
            let view = cx.new(|cx| OxiApp::new_with_demo(window, cx, None, Some(demo)));
            *slot_in.borrow_mut() = Some(view.clone());
            let shell = cx.new(|_| OxiShell::new(view));
            Root::new(shell, window, cx)
        });
        let app = slot.borrow().clone().expect("app view");
        let mut ui = Self {
            app,
            cx: VisualTestContext::from_window(handle.into(), cx),
        };
        ui.cx.update(|_, cx| cx.set_reduce_motion(true));
        ui.app.update(&mut ui.cx, |app, cx| {
            if let Some(session) = app.demo_session.as_mut() {
                session.open_chat(CHAT);
            }
            cx.notify();
        });
        ui.frames();
        ui
    }

    fn frames(&mut self) {
        for _ in 0..2 {
            self.cx.update(|window, cx| window.render_frame(cx));
        }
        self.cx.run_until_parked();
    }

    fn has(&mut self, id: impl Into<ElementId>) -> bool {
        let id = id.into();
        self.cx.update(|window, _| window.try_find(id).is_some())
    }

    fn click(&mut self, id: impl Into<ElementId>) {
        let id = id.into();
        self.cx.update(|window, cx| window.click(id, cx));
        self.frames();
    }

    fn set(&mut self, change: impl FnOnce(&mut LookOptions)) {
        self.app
            .update(&mut self.cx, |app, cx| app.set_look(cx, change));
        self.frames();
    }

    /// Open the message's menu with or without Shift held, say whether it
    /// has the reactions, and close it.
    fn menu_has_reactions(&mut self, modifiers: Modifiers) -> bool {
        self.menu_has("reaction-strip", CHAT, MESSAGE, modifiers)
    }

    fn menu_has(
        &mut self,
        id: &'static str,
        chat_id: ChatId,
        message_id: MessageId,
        modifiers: Modifiers,
    ) -> bool {
        self.cx.simulate_modifiers_change(modifiers);
        self.cx.update(|window, cx| {
            self.app.update(cx, |app, cx| {
                if let Some(session) = app.demo_session.as_mut() {
                    seed_reaction_options(session, chat_id, message_id);
                }
                let menu = MessageMenuState {
                    chat_id,
                    message_id,
                    position: point(px(400.), px(300.)),
                };
                app.open_message_menu(menu, window, cx);
            });
        });
        self.frames();
        let shown = self.has(id);
        self.app
            .update(&mut self.cx, |app, _| app.close_message_menu());
        self.cx.simulate_modifiers_change(Modifiers::default());
        self.frames();
        shown
    }
}

#[gpui_kit::test]
fn hidden_message_box_buttons_go_and_come_back(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("oxi-look-composer");
    let mut ui = Ui::new(cx);
    assert!(ui.has("composer-emoji"));
    ui.set(|look| look.show_button(ComposerButton::Emoji, false));
    assert!(!ui.has("composer-emoji"));
    assert!(ui.has("composer-attach"), "only the hidden one goes");
    ui.set(|look| look.show_button(ComposerButton::Emoji, true));
    assert!(ui.has("composer-emoji"));
}

#[gpui_kit::test]
fn hidden_main_menu_tiles_go_and_settings_stays(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("oxi-look-menu");
    let mut ui = Ui::new(cx);
    ui.set(|look| {
        look.show_entry(Entry::NewGroup, false);
        look.hide_night_mode = true;
    });
    ui.click("main-menu");
    let row = |entry: Entry| ("main-menu-row", entry as usize);
    assert!(!ui.has(row(Entry::NewGroup)));
    assert!(!ui.has("main-menu-night-switch"));
    assert!(ui.has(row(Entry::NewChannel)));
    assert!(ui.has(row(Entry::Settings)));
    assert!(ui.has(("main-menu-ghost", 1usize)));
    assert!(!ui.has(("main-menu-streamer", 1usize)), "off at first");
    ui.set(|look| look.show_streamer_mode = true);
    ui.click(("main-menu-streamer", 1usize));
    assert!(oxi::oxi::shared_prefs().streamer);
}

#[gpui_kit::test]
fn reactions_can_wait_for_a_modifier(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("oxi-look-reactions");
    let mut ui = Ui::new(cx);
    let plain = Modifiers::default();
    assert!(ui.menu_has_reactions(plain));
    ui.set(|look| look.menu_reactions = MenuVisibility::WithModifier);
    assert!(!ui.menu_has_reactions(plain));
    assert!(ui.menu_has_reactions(Modifiers::shift()));
    ui.set(|look| look.menu_reactions = MenuVisibility::Hidden);
    assert!(!ui.menu_has_reactions(Modifiers::shift()));
}

#[gpui_kit::test]
fn hidden_views_take_the_date_of_a_forward_along(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("oxi-look-views");
    let mut ui = Ui::new(cx);
    ui.app.update(&mut ui.cx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            session.open_chat(FORWARD_CHAT);
        }
        cx.notify();
    });
    ui.frames();
    let plain = Modifiers::default();
    let forward = MessageId(40);
    let date = "menu-original-date";
    assert!(ui.menu_has(date, FORWARD_CHAT, forward, plain));
    ui.set(|look| look.menu_views = MenuVisibility::Hidden);
    assert!(!ui.menu_has(date, FORWARD_CHAT, forward, plain));
    assert!(
        ui.menu_has("menu-copy", FORWARD_CHAT, forward, plain),
        "the rest stays"
    );
}

#[gpui_kit::test]
fn the_settings_page_changes_and_saves_the_look(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("oxi-look-page");
    let mut ui = Ui::new(cx);
    ui.app.update(&mut ui.cx, |app, cx| {
        app.open_settings_at(Page::Oxi, "oxi.remove_tail", cx);
    });
    ui.frames();
    ui.click("oxi.remove_tail");
    ui.click("oxi.mark_icons");
    ui.click("oxi.same_forum_corners");
    ui.click(("oxi-menu-tile", 0usize));
    ui.click(("oxi-composer-button", 0usize));
    let saved = load(&OxiApp::appearance_paths());
    assert_eq!(saved, *current());
    assert!(saved.remove_bubble_tail);
    assert!(saved.same_forum_corners);
    assert_eq!(saved.mark_style, MarkStyle::Icon);
    assert!(!saved.shows_entry(Entry::MyProfile));
    assert!(!saved.shows_button(ComposerButton::Attach));
}

#[gpui_kit::test]
fn shapes_and_marks_follow_the_options(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("oxi-look-shapes");
    let mut ui = Ui::new(cx);
    let default_width = mark_width(Mark::Deleted);
    assert_eq!(avatar_radius(px(40.)), px(20.), "a circle");
    assert!(small_bottom(true));

    ui.set(|look| {
        look.avatar_corners = 0;
        look.remove_bubble_tail = true;
        look.deleted_mark = "removed by its sender".into();
        look.mono_font = "No Such Font".into();
    });
    assert_eq!(avatar_radius(px(40.)), px(0.));
    assert_eq!(PhotoShape::Forum.radius(40.), px(0.), "never rounder");
    ui.set(|look| look.avatar_corners = AVATAR_CORNERS_MAX);
    assert_eq!(
        PhotoShape::Forum.radius(40.),
        px(12.),
        "squarer than a chat"
    );
    ui.set(|look| look.same_forum_corners = true);
    assert_eq!(PhotoShape::Forum.radius(40.), px(20.), "as a chat");
    ui.set(|look| look.avatar_corners = 0);
    assert_eq!(PhotoShape::Forum.radius(40.), px(0.));
    let corners = |ui: &mut Ui, joined_above, joined_below| {
        let look = BubbleLook {
            joined_above,
            joined_below,
            ..BubbleLook::demo()
        };
        ui.cx.update(|_, cx| look.corners(false, cx))
    };
    let last = corners(&mut ui, false, false);
    assert_eq!(last.bottom_left, last.top_right, "no tail");
    let middle = corners(&mut ui, true, true);
    assert!(middle.bottom_left < middle.top_right, "joined to the next");
    assert!(
        middle.top_left < middle.top_right,
        "joined to the one above"
    );
    assert!(mark_width(Mark::Deleted) > default_width);
    ui.set(|look| look.deleted_mark = "W".repeat(MARK_MAX_CHARS));
    // DejaVu Sans, a common Linux default, draws a W 11.9px wide at 12px.
    assert!(mark_width(Mark::Deleted) >= px(11.9 * MARK_MAX_CHARS as f32));
    assert_eq!(mark_width(Mark::Edited), default_width);
    assert!(!mono_font().contains("No Such"), "not installed");
}
