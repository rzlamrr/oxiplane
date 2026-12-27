//! What the display options change on screen.
use crate::ui::app::OxiApp;
use crate::ui::dialogs::group_admin_settings::GroupSettingsView;
use crate::ui::folder_tabs::FolderSlotKind;
use crate::ui::task_rig_tests::{demo_app, frames};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use oxi::ids::ChatId;
use oxi::notify_accounts::total_unread;
use oxi::oxi::display::{self, ChannelButton, DisplayPrefs};
use oxi::telegram::envelope::{ChannelMemberStatus, ChatFolderInfo, ChatKind};

fn open(cx: &mut TestAppContext) -> (Entity<OxiApp>, VisualTestContext) {
    let root = oxi::scratch::process_dir("oxi-oxi-display-ui");
    let _ = std::fs::create_dir_all(&root);
    oxi::settings::use_isolated_app_root(root);
    demo_app(cx)
}

fn change(app: &Entity<OxiApp>, vcx: &mut VisualTestContext, f: fn(&mut DisplayPrefs)) {
    app.update(vcx, |app, cx| app.set_display_prefs(cx, f));
    frames(vcx);
}

fn set_folders(app: &Entity<OxiApp>, vcx: &mut VisualTestContext, ids: &[i32]) {
    let folders: Vec<ChatFolderInfo> = ids
        .iter()
        .map(|&id| ChatFolderInfo {
            id,
            name: format!("Folder {id}").into(),
            icon_name: String::new(),
            color_id: -1,
            is_shareable: false,
            has_my_invite_links: false,
        })
        .collect();
    app.update(vcx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            session.chat_list.chat_folders = folders;
        }
        app.open_folder_tab(None, cx);
    });
    frames(vcx);
}

fn shows_all(app: &Entity<OxiApp>, vcx: &mut VisualTestContext) -> bool {
    app.read_with(vcx, |app, _| {
        app.folder_slots()
            .iter()
            .any(|slot| slot.kind == FolderSlotKind::All)
    })
}

fn folder(app: &Entity<OxiApp>, vcx: &mut VisualTestContext) -> Option<i32> {
    app.read_with(vcx, |app, _| app.chat_list.view.folder())
}

#[gpui_kit::test]
fn hiding_all_chats_opens_the_first_folder(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx);
    let vcx = &mut vcx;
    set_folders(&app, vcx, &[7, 8]);
    assert!(shows_all(&app, vcx));
    assert_eq!(folder(&app, vcx), None);

    change(&app, vcx, |prefs| prefs.all_chats_tab = false);
    assert!(!shows_all(&app, vcx));
    assert_eq!(folder(&app, vcx), Some(7), "the next frame moves over");
    app.update(vcx, |app, cx| app.open_folder_tab(None, cx));
    assert_eq!(folder(&app, vcx), Some(7), "and so does going back to all");

    // The last folder goes: the tab comes back rather than leave none.
    set_folders(&app, vcx, &[]);
    assert!(shows_all(&app, vcx));
    assert_eq!(folder(&app, vcx), None);
}

#[gpui_kit::test]
fn reactions_go_by_the_kind_of_the_chat(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx);
    let vcx = &mut vcx;
    let chat = app.update(vcx, |app, _| {
        let session = app.demo_session.as_mut()?;
        let chat = session
            .chats
            .values_mut()
            .find(|chat| matches!(chat.kind, ChatKind::Private { .. }))?;
        chat.unread_reaction_count = 3;
        Some(chat.id)
    });
    let chat = chat.expect("the demo has a private chat");
    let reactions = |app: &Entity<OxiApp>, vcx: &mut VisualTestContext, chat: ChatId| {
        app.read_with(vcx, |app, _| {
            app.session()
                .map(|session| (session.corner_counts(chat).1, session.shows_reactions(chat)))
        })
    };
    change(&app, vcx, |prefs| prefs.group_reactions = false);
    assert_eq!(reactions(&app, vcx, chat), Some((3, true)));
    change(&app, vcx, |prefs| prefs.private_reactions = false);
    assert_eq!(reactions(&app, vcx, chat), Some((0, false)));

    // The same chat as Saved Messages: its reactions are tags.
    app.update(vcx, |app, _| {
        if let Some(session) = app.demo_session.as_mut() {
            session.my_user_id = Some(chat.0);
        }
    });
    assert_eq!(reactions(&app, vcx, chat), Some((3, true)));
}

#[gpui_kit::test]
fn the_icon_count_goes_and_comes_back(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx);
    let vcx = &mut vcx;
    let count = |app: &Entity<OxiApp>, vcx: &mut VisualTestContext| {
        app.read_with(vcx, |app, _| total_unread(app.session()).count)
    };
    let before = count(&app, vcx);
    assert!(before > 0, "the demo has unread chats");
    change(&app, vcx, |prefs| prefs.icon_count = false);
    assert_eq!(count(&app, vcx), 0);
    change(&app, vcx, |prefs| prefs.icon_count = true);
    assert_eq!(count(&app, vcx), before);
}

#[gpui_kit::test]
fn a_change_is_saved(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx);
    change(&app, &mut vcx, |prefs| prefs.plain_replies = true);
    assert!(display::load(&OxiApp::appearance_paths()).plain_replies);
}

#[gpui_kit::test]
fn who_runs_a_channel_gets_its_admin_buttons(cx: &mut TestAppContext) {
    const CHANNEL: ChatId = ChatId(13);
    let (app, mut vcx) = open(cx);
    let vcx = &mut vcx;
    let shown = |vcx: &mut VisualTestContext| {
        frames(vcx);
        ["chat-recent-actions", "chat-administrators"]
            .map(|id| vcx.update(|window, _| window.try_find(id).is_some()))
    };
    let status = |vcx: &mut VisualTestContext, status: ChannelMemberStatus| {
        app.update(vcx, |app, cx| {
            if let Some(session) = app.demo_session.as_mut() {
                session.open_chat(CHANNEL);
                if let Some(chat) = session.chats.get_mut(&CHANNEL.0) {
                    chat.assume_member_status(Some(status));
                }
            }
            cx.notify();
        });
    };
    vcx.simulate_resize(size(px(1400.), px(900.)));
    status(vcx, ChannelMemberStatus::Member);
    assert_eq!(shown(vcx), [false, false], "a reader has nothing to run");
    status(vcx, ChannelMemberStatus::Creator);
    assert_eq!(shown(vcx), [true, true]);

    vcx.update(|window, cx| window.click("chat-recent-actions", cx));
    frames(vcx);
    let page = |vcx: &mut VisualTestContext| {
        app.update(vcx, |app, cx| {
            let dialog = app.admin.group_settings_dialog.as_ref();
            let page = dialog.map(|dialog| (dialog.chat_id, dialog.view.clone()));
            app.close_group_settings_dialog(cx);
            page
        })
    };
    assert_eq!(page(vcx), Some((CHANNEL, GroupSettingsView::RecentActions)));

    vcx.simulate_resize(size(px(600.), px(900.)));
    assert_eq!(shown(vcx), [false, false], "the title needs the room");
    vcx.simulate_resize(size(px(1400.), px(900.)));
    assert_eq!(shown(vcx), [true, true]);
    change(&app, vcx, |prefs| prefs.admin_buttons = false);
    assert_eq!(shown(vcx), [false, false]);
}

#[gpui_kit::test]
fn a_channel_leads_to_its_discussion_or_to_mute(cx: &mut TestAppContext) {
    const CHANNEL: ChatId = ChatId(13);
    let (app, mut vcx) = open(cx);
    let vcx = &mut vcx;
    let group = app.update(vcx, |app, cx| {
        cx.notify();
        let session = app.demo_session.as_mut()?;
        session.open_chat(CHANNEL);
        let group = session.chats.keys().copied().find(|&id| id != CHANNEL.0)?;
        let chat = session.chats.get_mut(&CHANNEL.0)?;
        chat.assume_member_status(Some(ChannelMemberStatus::Member));
        let ChatKind::Supergroup { supergroup_id, .. } = chat.kind else {
            return None;
        };
        let sink: std::sync::Arc<dyn oxi::diagnostics::DiagnosticSink> =
            std::sync::Arc::new(oxi::diagnostics::MemorySink::new());
        let json = format!(
            r#"{{"@type":"updateSupergroupFullInfo","supergroup_id":{supergroup_id},"supergroup_full_info":{{"@type":"supergroupFullInfo","linked_chat_id":{group}}}}}"#
        );
        let seq = std::sync::atomic::AtomicU64::new(1_000_000);
        session.apply(oxi::telegram::client::copy_and_parse(&json, &seq, &sink)?);
        Some(group)
    });
    let group = group.expect("the demo channel and another chat");
    frames(vcx);
    // How wide each button is; none where it does not show.
    let widths = |vcx: &mut VisualTestContext| {
        ["channel-discuss", "channel-mute-toggle"].map(|id| {
            vcx.update(|window, _| {
                window
                    .try_find(id)
                    .map(|found| f32::from(found.bounds().size.width))
            })
        })
    };
    let [discuss, mute] = widths(vcx).map(Option::unwrap_or_default);
    assert!(
        discuss > 200. && mute > 0. && mute < 96.,
        "{discuss} {mute}"
    );

    change(&app, vcx, |prefs| prefs.channel_bar = ChannelButton::Mute);
    let [discuss, mute] = widths(vcx).map(Option::unwrap_or_default);
    assert!(
        mute > 200. && discuss > 0. && discuss < 200.,
        "{discuss} {mute}"
    );

    change(&app, vcx, |prefs| prefs.channel_bar = ChannelButton::Hidden);
    assert_eq!(widths(vcx), [None, None]);

    change(&app, vcx, |prefs| {
        prefs.channel_bar = ChannelButton::Discuss
    });
    vcx.update(|window, cx| window.click("channel-discuss", cx));
    frames(vcx);
    let opened = app.read_with(vcx, |app, _| app.session()?.open_chat_id());
    assert_eq!(opened, Some(ChatId(group)));
}
