//! The Oxi features in the window (gpui-kit's test support needs the
//! `demo-capture` feature).
use crate::ui::app::OxiApp;
use crate::ui::capture_block::SHARING_APPLIED;
use crate::ui::keybindings::bind_keys;
use crate::ui::menu_states::MessageMenuState;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::{DialogKind, OxiShell};
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, Focusable, TestAppContext, VisualTestContext, point, px, size};
use oxi::diagnostics::{DiagnosticSink, MemorySink};
use oxi::ids::{ChatId, MessageId};
use oxi::oxi::{OxiPrefs, set_shared_prefs, shared_prefs};
use oxi::settings_catalog::Page;
use oxi::telegram::client::copy_and_parse;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

const CHAT: ChatId = crate::ui::message_menu_ui::origin_rows::TIMES_CHAT;
const MESSAGE: MessageId = MessageId(71);

struct Ui {
    app: Entity<OxiApp>,
    shell: Entity<OxiShell>,
    cx: VisualTestContext,
}

impl Ui {
    /// The chat with message 71 open, the switches at their defaults.
    fn new(cx: &mut TestAppContext) -> Self {
        let root = oxi::scratch::process_dir("oxi-oxi-ui");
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
        set_shared_prefs(OxiPrefs::default());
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

    fn update_arrives(&mut self, json: &str) {
        let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
        let owned = copy_and_parse(json, &AtomicU64::new(1_000_000), &sink).expect("parses");
        self.app.update(&mut self.cx, |app, cx| {
            if let Some(session) = app.demo_session.as_mut() {
                session.apply(owned);
            }
            cx.notify();
        });
        self.frames();
    }

    fn someone_deletes_it(&mut self) {
        self.update_arrives(&format!(
            r#"{{"@type":"updateDeleteMessages","chat_id":{},"message_ids":[{}],"is_permanent":true,"from_cache":false}}"#,
            CHAT.0, MESSAGE.0
        ));
    }

    fn someone_edits_it(&mut self) {
        self.update_arrives(&format!(
            r#"{{"@type":"updateMessageContent","chat_id":{},"message_id":{},"new_content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"changed","entities":[]}}}}}}"#,
            CHAT.0, MESSAGE.0
        ));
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

    fn dialog(&mut self) -> Option<DialogKind> {
        self.shell
            .read_with(&self.cx, |shell, _| shell.open_dialog.kind())
    }

    fn open_kept_box(&mut self) {
        self.app
            .update(&mut self.cx, |app, cx| app.open_kept_box(cx));
        self.frames();
        self.cx
            .executor()
            .advance_clock(std::time::Duration::from_millis(300));
        self.frames();
        assert_eq!(self.dialog(), Some(DialogKind::KeptMessages));
    }

    fn loaded(&mut self) -> Option<bool> {
        self.app.read_with(&self.cx, |app, _| {
            let message = app.session()?.loaded_message(CHAT, MESSAGE)?;
            Some(message.is_deleted())
        })
    }

    fn open_oxi_page(&mut self) {
        // Tall enough for the whole page.
        self.cx.simulate_resize(size(px(1100.), px(2400.)));
        self.app.update(&mut self.cx, |app, cx| {
            app.open_settings(Some(Page::Oxi), cx);
            cx.notify();
        });
        self.frames();
    }
}

#[gpui_kit::test]
fn a_deleted_message_offers_only_what_works_without_telegram(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    ui.open_menu();
    assert!(ui.has("menu-copy"));
    assert!(!ui.has("menu-remove-copy"), "it is still on Telegram");
    ui.app.update(&mut ui.cx, |app, _| app.close_message_menu());

    ui.someone_deletes_it();
    assert_eq!(ui.loaded(), Some(true));
    ui.open_menu();
    assert!(ui.has("menu-copy"));
    for gone in ["menu-reply", "menu-forward", "menu-pin", "menu-delete"] {
        assert!(!ui.has(gone), "{gone} needs the message on Telegram");
    }
    // A double click or a swipe doesn't reply either.
    ui.app.update_in(&mut ui.cx, |app, window, cx| {
        app.begin_reply_from_message(CHAT, MESSAGE, window, cx);
        assert!(app.chat_ui.reply().is_none());
    });
    ui.click("menu-remove-copy");
    assert_eq!(ui.loaded(), None);
}

#[gpui_kit::test]
fn an_edited_message_shows_its_earlier_text(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    ui.open_menu();
    assert!(!ui.has("menu-edit-history"), "never edited");
    ui.app.update(&mut ui.cx, |app, _| app.close_message_menu());

    let first = ui.app.read_with(&ui.cx, |app, _| {
        let message = app.session()?.loaded_message(CHAT, MESSAGE)?;
        oxi::oxi::kept::editable_text(&message.content)
    });
    ui.someone_edits_it();
    ui.open_menu();
    ui.click("menu-edit-history");
    ui.cx
        .executor()
        .advance_clock(std::time::Duration::from_millis(300));
    ui.frames();
    let open = ui
        .shell
        .read_with(&ui.cx, |shell, _| shell.open_dialog.kind());
    assert_eq!(open, Some(DialogKind::EditHistory));
    assert!(ui.cx.debug_bounds("edit-history").is_some());
    let texts: Vec<String> = ui.app.read_with(&ui.cx, |app, _| {
        let entries = app.edit_history_entries();
        entries.into_iter().map(|(_, text)| text).collect()
    });
    assert_eq!(texts, ["changed".to_string(), first.expect("a text")]);
}

#[gpui_kit::test]
fn the_settings_page_switches_ghost_mode_and_saves_it(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    ui.open_oxi_page();
    assert!(!shared_prefs().ghost);
    ui.click("oxi.ghost");
    assert!(shared_prefs().ghost);
    let saved = oxi::oxi::prefs::load(&OxiApp::appearance_paths());
    assert!(saved.ghost, "kept for the next start");
}

/// The menu, the tray and the page change and show the account on screen.
#[gpui_kit::test]
fn separate_ghost_mode_is_the_viewed_accounts(cx: &mut TestAppContext) {
    use oxi::ids::AccountKey;
    use oxi::oxi::{ghost, prefs};
    use oxi::tray::{TrayToggle, TrayToggles};
    let mut ui = Ui::new(cx);
    ui.open_oxi_page();
    ui.click("oxi.ghost_separate");
    ui.click("oxi.ghost");
    let (first, second) = (AccountKey::primary(), AccountKey("second".into()));
    assert!(prefs(&first).ghost && !prefs(&second).ghost);
    let paths = OxiApp::appearance_paths();
    assert_eq!(ghost::load(&paths), ghost::current());

    ui.app.update(&mut ui.cx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            session.account = second.clone();
        }
        let tray = |app: &OxiApp| match TrayToggles::for_session(app.session(), false) {
            TrayToggles::Shown { ghost, .. } => ghost,
            TrayToggles::Hidden => None,
        };
        assert!(!app.oxi_prefs().ghost);
        assert_eq!(tray(app), Some(false));
        app.set_oxi_prefs(cx, |prefs| prefs.hide_typing = false);
        app.toggle_from_tray(TrayToggle::Ghost, cx);
        assert_eq!(tray(app), Some(true));
        app.toggle_from_tray(TrayToggle::Ghost, cx);
    });
    assert!(prefs(&first).ghost && prefs(&first).hide_typing);
    assert!(!prefs(&second).ghost && !prefs(&second).hide_typing);

    ui.click("oxi.ghost_separate");
    assert!(!prefs(&first).ghost, "what the page showed is everyone's");
    assert!(!shared_prefs().hide_typing);
}

#[gpui_kit::test]
fn streamer_mode_hides_the_window_at_once(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    ui.open_oxi_page();
    let applied = || SHARING_APPLIED.with(|applied| applied.borrow().last().copied());
    assert_ne!(applied(), Some(true));
    ui.click("oxi.streamer");
    assert_eq!(applied(), Some(true));
    ui.click("oxi.streamer");
    assert_eq!(applied(), Some(false));
}

#[gpui_kit::test]
fn the_tray_switches_ghost_and_streamer_mode(cx: &mut TestAppContext) {
    use oxi::tray::{TrayToggle, TrayToggles};
    let mut ui = Ui::new(cx);
    ui.app.update(&mut ui.cx, |app, cx| {
        app.toggle_from_tray(TrayToggle::Ghost, cx);
        app.toggle_from_tray(TrayToggle::Streamer, cx);
    });
    assert!(shared_prefs().ghost && shared_prefs().streamer);
    let shown = |ui: &mut Ui| {
        ui.app.read_with(&ui.cx, |app, _| {
            match TrayToggles::for_session(app.session(), false) {
                TrayToggles::Shown {
                    ghost, streamer, ..
                } => (ghost, streamer),
                TrayToggles::Hidden => (None, None),
            }
        })
    };
    assert_eq!(shown(&mut ui), (Some(true), None), "AyuGram's defaults");
    ui.app.update(&mut ui.cx, |app, cx| {
        app.toggle_from_tray(TrayToggle::Ghost, cx);
        app.set_look(cx, |look| {
            look.hide_tray_ghost = true;
            look.show_tray_streamer = true;
        });
    });
    assert!(!shared_prefs().ghost);
    assert_eq!(shown(&mut ui), (None, Some(true)));
}

#[gpui_kit::test]
fn read_up_to_here_is_offered_while_receipts_are_hidden(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    ui.open_menu();
    assert!(!ui.has("menu-read-up-to-here"), "receipts are sent anyway");
    set_shared_prefs(OxiPrefs {
        ghost: true,
        ..OxiPrefs::default()
    });
    ui.open_menu();
    assert!(ui.has("menu-read-up-to-here"));
    ui.someone_deletes_it();
    ui.open_menu();
    assert!(!ui.has("menu-read-up-to-here"), "gone from Telegram");
}

#[gpui_kit::test]
fn the_deleted_messages_box_lists_finds_and_removes_them(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    let kept = |ui: &mut Ui| {
        ui.app.read_with(&ui.cx, |app, _| {
            app.session()
                .map_or(0, |session| session.kept_messages(CHAT).len())
        })
    };
    assert_eq!(kept(&mut ui), 0);
    ui.someone_deletes_it();
    assert_eq!(kept(&mut ui), 1);

    ui.open_kept_box();
    let row: &'static str = Box::leak(format!("kept-message-{}", MESSAGE.0).into_boxed_str());
    ui.click(row);
    assert_eq!(ui.dialog(), None, "the row leads to the message");
    let jump = ui.app.read_with(&ui.cx, |app, _| {
        app.session()?.search.chat_search.jump.message_id()
    });
    assert_eq!(jump, Some(MESSAGE));

    ui.open_kept_box();
    ui.click("kept-remove-all");
    ui.click("kept-remove-cancel");
    assert_eq!(kept(&mut ui), 1, "asked first");
    ui.click("kept-remove-all");
    ui.click("kept-remove-confirm");
    assert_eq!(kept(&mut ui), 0);
    assert_eq!(ui.loaded(), None);
    assert_eq!(ui.dialog(), None);
}

#[gpui_kit::test]
fn settings_deletes_everything_kept_after_asking(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    ui.someone_deletes_it();
    ui.app.update(&mut ui.cx, |app, cx| {
        app.open_settings(Some(Page::Oxi), cx);
        app.settings.oxi_part = crate::ui::settings_window::OxiPart::Messages;
        cx.notify();
    });
    ui.frames();
    let kept = |ui: &mut Ui| {
        ui.app.read_with(&ui.cx, |app, _| {
            app.session().map(|session| session.oxi.kept_counts())
        })
    };
    ui.click("oxi.forget_kept");
    ui.click("cancel");
    assert_eq!(kept(&mut ui), Some((1, 0)), "asked first");
    ui.click("oxi.forget_kept");
    ui.click("ok");
    assert_eq!(kept(&mut ui), Some((0, 0)));
    assert!(!ui.has("oxi.forget_kept"), "nothing is left to delete");
}

#[gpui_kit::test]
fn turning_saving_off_deletes_every_accounts_file(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    let root = oxi::scratch::unique_dir("oxi-kept-off");
    let file = root.join("accounts/account-3/kept-messages.bin");
    std::fs::create_dir_all(file.parent().expect("folder")).expect("account folder");
    std::fs::write(&file, b"OXK1").expect("a file of an account that is not open");
    let root_in = root.clone();
    ui.app.update(&mut ui.cx, |app, cx| {
        app.background.test_root = Some(root_in);
        app.set_oxi_prefs(cx, |prefs| prefs.keep_edits = false);
    });
    assert!(file.exists(), "another switch leaves it");
    ui.app.update(&mut ui.cx, |app, cx| {
        app.set_oxi_prefs(cx, |prefs| prefs.save_kept = false);
    });
    assert!(!file.exists());
}
