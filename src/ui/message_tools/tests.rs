//! The message tools in the window (gpui-kit's test support needs the
//! `demo-capture` feature).
use crate::ui::app::OxiApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::menu_states::MessageMenuState;
use crate::ui::message_menu_state::MessageMenuPage;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::{DialogKind, OxiShell};
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Entity, Focusable, Modifiers, TestAppContext, VisualTestContext, point, px, size,
};
use oxi::ids::{ChatId, MessageId};
use oxi::oxi::look::MenuVisibility;
use oxi::oxi::tools::{ToolPrefs, prefs, set_prefs};

const CHAT: ChatId = crate::ui::message_menu_ui::origin_rows::TIMES_CHAT;
const MESSAGE: MessageId = MessageId(71);

struct Ui {
    app: Entity<OxiApp>,
    shell: Entity<OxiShell>,
    cx: VisualTestContext,
}

impl Ui {
    fn new(cx: &mut TestAppContext) -> Self {
        let root = oxi::scratch::process_dir("oxi-oxi-tools-ui");
        let _ = std::fs::create_dir_all(&root);
        oxi::settings::use_isolated_app_root(root);
        cx.update(gpui_kit::init);
        cx.update(bind_keys);
        let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let slot_in = slot.clone();
        let handle = cx.open_window(size(px(1100.), px(900.)), move |window, cx| {
            let demo = ScreenshotDemo::named("ready-origin-menus");
            let view = cx.new(|cx| OxiApp::new_with_demo(window, cx, None, Some(demo)));
            let focus = view.focus_handle(cx);
            window.focus(&focus, cx);
            let shell = cx.new(|_| OxiShell::new(view.clone()));
            *slot_in.borrow_mut() = Some((view, shell.clone()));
            Root::new(shell, window, cx)
        });
        let (app, shell) = slot.borrow().clone().expect("app view");
        let mut ui = Self {
            app,
            shell,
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

    fn has(&mut self, id: &'static str) -> bool {
        self.cx.update(|window, _| window.try_find(id).is_some())
    }

    fn click(&mut self, id: &'static str) {
        self.cx.update(|window, cx| window.click(id, cx));
        self.frames();
    }

    fn open_menu(&mut self) {
        self.cx.update(|window, cx| {
            self.app.update(cx, |app, cx| {
                let menu = MessageMenuState {
                    chat_id: CHAT,
                    message_id: MESSAGE,
                    position: point(px(400.), px(300.)),
                };
                app.open_message_menu(menu, window, cx);
            });
        });
        self.frames();
    }

    fn select_message(&mut self) {
        self.app.update(&mut self.cx, |app, cx| {
            app.toggle_forward_select(CHAT, MESSAGE, false, cx);
        });
        self.frames();
    }

    fn dialog(&mut self) -> Option<DialogKind> {
        self.cx
            .executor()
            .advance_clock(std::time::Duration::from_millis(300));
        self.frames();
        self.shell
            .read_with(&self.cx, |shell, _| shell.open_dialog.kind())
    }
}

/// Every entry of the menu's own, always.
fn shown() -> ToolPrefs {
    ToolPrefs {
        details: MenuVisibility::Visible,
        repeat: MenuVisibility::Visible,
        add_filter: MenuVisibility::Visible,
        user_messages: MenuVisibility::Visible,
        hide: MenuVisibility::Visible,
        ..ToolPrefs::default()
    }
}

#[gpui_kit::test]
fn an_entry_set_to_the_key_shows_only_with_it(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    set_prefs(ToolPrefs::default());
    ui.open_menu();
    assert!(!ui.has("menu-details") && !ui.has("menu-hide-message"));
    ui.app.update(&mut ui.cx, |app, _| app.close_message_menu());
    ui.cx.simulate_modifiers_change(Modifiers::shift());
    ui.open_menu();
    assert!(ui.has("menu-details"), "opened with Shift held");
    assert!(!ui.has("menu-hide-message"), "never");
}

#[gpui_kit::test]
fn a_hidden_message_comes_back_from_the_chats_menu(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    set_prefs(shown());
    let rows = |ui: &mut Ui| {
        ui.app.read_with(&ui.cx, |app, _| {
            app.history
                .rows
                .iter()
                .flat_map(|row| row.messages())
                .any(|message| message.id == MESSAGE)
        })
    };
    let toggle = |ui: &mut Ui| {
        ui.app
            .read_with(&ui.cx, |app, _| app.hidden_messages_toggle(CHAT))
    };
    assert!(rows(&mut ui));
    assert_eq!(toggle(&mut ui), None);
    ui.open_menu();
    ui.click("menu-hide-message");
    assert!(!rows(&mut ui));
    assert_eq!(toggle(&mut ui), Some(false), "offered with filters off");

    ui.app
        .update(&mut ui.cx, |app, cx| app.toggle_hidden_messages(CHAT, cx));
    ui.frames();
    assert!(rows(&mut ui), "shown for now");
    ui.open_menu();
    ui.click("menu-hide-message");
    ui.app
        .update(&mut ui.cx, |app, cx| app.toggle_hidden_messages(CHAT, cx));
    ui.frames();
    assert!(rows(&mut ui), "no longer hidden");
}

#[gpui_kit::test]
fn details_open_in_the_menu_and_copy_their_value(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    ui.open_menu();
    assert!(!ui.has("menu-details"), "off in tests until switched on");
    ui.app.update(&mut ui.cx, |app, _| app.close_message_menu());

    set_prefs(shown());
    ui.open_menu();
    ui.click("menu-details");
    let page = ui
        .app
        .read_with(&ui.cx, |app, _| app.message_ui.menu.page());
    assert_eq!(page, MessageMenuPage::Details);
    // The first line is the message's id, here not a server one.
    ui.click("menu-detail-1");
    let copied = ui.cx.update(|_, cx| cx.read_from_clipboard());
    assert_eq!(copied.and_then(|item| item.text()).as_deref(), Some("71"));
    assert!(!ui.has("menu-detail-1"), "a copy closes the menu");
}

#[gpui_kit::test]
fn a_kept_deleted_message_can_be_forwarded(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    set_prefs(ToolPrefs::default());
    ui.app.update(&mut ui.cx, |app, _| {
        let session = app.demo_session.as_mut().expect("demo");
        let history = session.histories.get_mut(&CHAT.0).expect("history");
        let mut message = history.messages.get(&MESSAGE.0).expect("message").clone();
        message.extras.deleted_at = 1_700_000_000;
        history.messages.insert(MESSAGE.0, message);
    });
    ui.open_menu();
    assert!(ui.has("menu-remove-copy"), "it is a kept message");
    assert!(ui.has("menu-forward"));
    assert!(!ui.has("menu-select"));
}

#[gpui_kit::test]
fn a_selection_becomes_a_picture_on_the_clipboard(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    ui.select_message();
    assert!(!ui.has("selection-shot"), "off in tests until switched on");
    set_prefs(ToolPrefs::default());
    ui.frames();
    ui.click("selection-shot");
    assert_eq!(ui.dialog(), Some(DialogKind::MessageShot));
    let selecting = ui.app.read_with(&ui.cx, |app, _| app.selecting_in(CHAT));
    assert!(!selecting, "its checks would be in the picture");

    ui.click("message-shot-copy");
    for _ in 0..3 {
        ui.frames();
    }
    let item = ui.cx.update(|_, cx| cx.read_from_clipboard());
    let image = item
        .and_then(|item| {
            item.entries().iter().find_map(|entry| match entry {
                gpui_kit::ClipboardEntry::Image(image) => Some(image.bytes.clone()),
                _ => None,
            })
        })
        .expect("a picture");
    let picture = image::load_from_memory(&image).expect("a PNG");
    assert!(picture.width() >= 500 && picture.height() > 20);
    assert_eq!(ui.dialog(), None, "a copy closes the box");
}

#[gpui_kit::test]
fn the_box_remembers_its_options(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    set_prefs(ToolPrefs::default());
    ui.select_message();
    ui.click("selection-shot");
    assert_eq!(ui.dialog(), Some(DialogKind::MessageShot));
    ui.click("message-shot-reactions");
    assert!(prefs().shot_reactions);
    let saved = oxi::oxi::tools::load(&OxiApp::appearance_paths());
    assert!(saved.shot_reactions, "kept for the next start");
}
