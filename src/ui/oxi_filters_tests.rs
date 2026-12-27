//! Message filters in the window (gpui-kit's test support needs the
//! `demo-capture` feature).
use crate::ui::app::OxiApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::menu_states::MessageMenuState;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::OxiShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, Focusable, TestAppContext, VisualTestContext, point, px, size};
use oxi::ids::{ChatId, MessageId};
use oxi::oxi::filters::{RegexFilter, Rules, current};
use oxi::settings_catalog::Page;

const CHAT: ChatId = crate::ui::message_menu_ui::origin_rows::TIMES_CHAT;
const MESSAGE: MessageId = MessageId(71);

struct Ui {
    app: Entity<OxiApp>,
    cx: VisualTestContext,
}

impl Ui {
    /// The chat with message 71 open, no rules set.
    fn new(cx: &mut TestAppContext) -> Self {
        let root = oxi::scratch::process_dir("oxi-filters-ui");
        let _ = std::fs::create_dir_all(&root);
        oxi::settings::use_isolated_app_root(root);
        cx.update(gpui_kit::init);
        cx.update(bind_keys);
        let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let slot_in = slot.clone();
        let handle = cx.open_window(size(px(1100.), px(1800.)), move |window, cx| {
            let demo = ScreenshotDemo::named("ready-origin-menus");
            let view = cx.new(|cx| OxiApp::new_with_demo(window, cx, None, Some(demo)));
            let focus = view.focus_handle(cx);
            window.focus(&focus, cx);
            let shell = cx.new(|_| OxiShell::new(view.clone()));
            *slot_in.borrow_mut() = Some(view);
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
        for _ in 0..3 {
            self.cx.update(|window, cx| window.render_frame(cx));
        }
        self.cx.run_until_parked();
    }

    fn settle(&mut self) {
        self.cx
            .executor()
            .advance_clock(std::time::Duration::from_millis(300));
        self.frames();
    }

    fn has(&mut self, id: &'static str) -> bool {
        self.cx.update(|window, _| window.try_find(id).is_some())
    }

    fn click(&mut self, id: &'static str) {
        self.cx.update(|window, cx| window.click(id, cx));
        self.settle();
    }

    fn change(&mut self, f: impl FnOnce(&mut Rules)) {
        self.app
            .update(&mut self.cx, |app, cx| app.change_message_filters(cx, f));
        self.frames();
    }

    /// The ids in the rows of the history.
    fn rows(&mut self) -> Vec<i64> {
        self.app.read_with(&self.cx, |app, _| {
            app.history
                .rows
                .iter()
                .flat_map(|row| row.messages())
                .map(|message| message.id.0)
                .collect()
        })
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
}

#[gpui_kit::test]
fn hidden_messages_leave_the_rows_and_come_back(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    let all = ui.rows();
    assert!(all.contains(&MESSAGE.0));
    ui.change(|rules| {
        rules.enabled = true;
        rules.enabled_in_chats = true;
        rules.put(RegexFilter::new(".", None));
    });
    assert!(!ui.rows().contains(&MESSAGE.0), "a match has no row");
    let toggle = |ui: &mut Ui| {
        ui.app
            .read_with(&ui.cx, |app, _| app.hidden_messages_toggle(CHAT))
    };
    assert_eq!(toggle(&mut ui), Some(false));
    let seen = ui.app.read_with(&ui.cx, |app, _| {
        app.seen_with_hidden(CHAT, Vec::new()).contains(&MESSAGE)
    });
    assert!(seen, "a chat with only hidden messages is still read");

    ui.app
        .update(&mut ui.cx, |app, cx| app.toggle_hidden_messages(CHAT, cx));
    ui.frames();
    assert_eq!(ui.rows(), all);
    assert_eq!(toggle(&mut ui), Some(true));
    ui.change(|rules| rules.enabled = false);
    assert_eq!(ui.rows(), all);
    assert_eq!(toggle(&mut ui), None);
}

#[gpui_kit::test]
fn a_filter_is_written_from_a_message(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    oxi::oxi::tools::set_prefs(oxi::oxi::tools::ToolPrefs::default());
    ui.open_menu();
    assert!(!ui.has("menu-filter-like-this"), "filters are off");
    ui.app.update(&mut ui.cx, |app, _| app.close_message_menu());
    ui.change(|rules| {
        rules.enabled = true;
        rules.enabled_in_chats = true;
    });
    ui.open_menu();
    ui.click("menu-filter-like-this");
    assert!(ui.cx.debug_bounds("message-filter-editor").is_some());
    ui.click("filter-save");
    assert_eq!(current().rules().filters.len(), 1);
    assert!(!ui.rows().contains(&MESSAGE.0), "the message it came from");
    assert!(ui.cx.debug_bounds("message-filters").is_some());
    let saved = oxi::oxi::filters::rules::load(&OxiApp::appearance_paths());
    assert_eq!(&saved, current().rules(), "kept for the next start");
}

#[gpui_kit::test]
fn settings_switch_filters_and_open_the_list(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    // Tall enough for the whole page.
    ui.cx.simulate_resize(size(px(1200.), px(3200.)));
    ui.app.update(&mut ui.cx, |app, cx| {
        app.open_settings_at(Page::Oxi, "oxi.filters", cx);
        cx.notify();
    });
    ui.frames();
    ui.click("oxi.filters");
    assert!(current().rules().enabled);
    ui.click("oxi.filters_list");
    assert!(ui.cx.debug_bounds("message-filters").is_some());
}

#[gpui_kit::test]
fn a_copied_list_imports_after_a_question(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    ui.change(|rules| rules.put(RegexFilter::new("casino", None)));
    let open = |ui: &mut Ui| {
        ui.app
            .update(&mut ui.cx, |app, cx| app.open_message_filters(None, cx));
        ui.settle();
    };
    open(&mut ui);
    ui.click("filters-export");
    ui.click("filters-clear");
    ui.click("filters-clear-ok");
    assert!(current().rules().filters.is_empty());
    ui.click("filters-import");
    assert!(current().rules().filters.is_empty(), "asks first");
    ui.click("filters-import-ok");
    assert_eq!(current().rules().filters.len(), 1);
}
