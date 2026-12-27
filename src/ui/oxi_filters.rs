//! Message filters in the interface: changing the rules, the box with the
//! lists and the editor, and the entries of the chat's and the message's
//! menus. The switches are in Settings (`settings_window/oxi_filters.rs`);
//! what is hidden is decided in `oxi::oxi::filters`.
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use super::message_menu_ui::{MenuRow, menu_row};
use super::settings_window::rows::{group, link_row};
use super::shell::{DialogKind, OxiShell, dialog_title, one_shot_dialog_content};
use super::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use oxi::ids::{ChatId, MessageId};
use oxi::lang::{keys, tr, tr_with};
use oxi::message_menu::order;
use oxi::oxi::filters::backup::{Import, ImportError, export, plan_import};
use oxi::oxi::filters::state::sender_dialog;
use oxi::oxi::filters::{RegexFilter, Rules, chat_ids_of, check_pattern, current};
use oxi::state::HistoryMessage;
use oxi::telegram::envelope::effective_content;

const BOX_WIDTH: f32 = 440.;
/// Loaded messages past which a view that shows almost none of them stops
/// asking for more by itself.
const SPARSE_LOADED: usize = 1000;
const SPARSE_SHOWN: usize = 30;
/// The two entries follow Report's block in the message's menu.
const FILTER_LIKE_THIS: u8 = order::REPORT + 1;
const HIDE_SENDER: u8 = order::REPORT + 2;

/// The filters box: one of its screens.
pub(super) enum FiltersBox {
    /// Every filter and hidden sender, or one chat's filters. A chat goes
    /// by the id the rules use.
    List(Option<i64>),
    Edit(FilterEditor),
    /// A list read from the clipboard, to confirm.
    Import(Box<Import>),
    /// "Delete all filters", to confirm.
    Clear,
}

/// A filter being written.
pub(super) struct FilterEditor {
    /// The filter as it will be saved, but for its text.
    draft: RegexFilter,
    /// Not saved before: there is nothing to delete.
    is_new: bool,
    /// The chat "Only in …" means; `None` offers no choice.
    chat: Option<i64>,
    text: Entity<TextareaState>,
    _changes: Subscription,
}

fn button_label(on: bool) -> &'static str {
    tr(if on {
        keys::Q_OXI_FILTERS_UNHIDE_SENDER
    } else {
        keys::Q_OXI_FILTERS_HIDE_SENDER
    })
}

impl OxiApp {
    /// The single funnel for the rules: change, save, and have every
    /// account signed in take them now.
    pub(super) fn change_message_filters(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Rules),
    ) {
        let mut rules = current().rules().clone();
        f(&mut rules);
        oxi::oxi::filters::rules::save(&Self::appearance_paths(), &rules);
        let engine = oxi::oxi::filters::install(rules);
        for live in self.background.live_clients_mut() {
            live.driver.session.set_message_filters(engine.clone());
        }
        if let Some(live) = self.live.as_mut() {
            live.driver.session.set_message_filters(engine);
            // A failed send is tried again with the next update.
            let _ = live.driver.refetch_blocked_senders();
        } else if let Some(demo) = self.demo_session.as_mut() {
            demo.set_message_filters(engine);
        }
        cx.notify();
        cx.refresh_windows();
    }

    fn show_filters_box(&mut self, screen: FiltersBox, cx: &mut Context<Self>) {
        self.dialogs.message_filters = Some(screen);
        self.open_box(DialogKind::MessageFilters);
        cx.notify();
    }

    /// The filters box: all filters, or the ones that apply in `chat`.
    pub(super) fn open_message_filters(&mut self, chat: Option<ChatId>, cx: &mut Context<Self>) {
        let dialog = chat.and_then(|chat| Some(self.session()?.filter_dialog(chat)));
        self.show_filters_box(FiltersBox::List(dialog), cx);
    }

    fn close_message_filters(&mut self, cx: &mut Context<Self>) {
        self.dialogs.message_filters = None;
        cx.notify();
    }

    fn edit_message_filter(
        &mut self,
        draft: RegexFilter,
        is_new: bool,
        chat: Option<i64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(tr(keys::Q_OXI_FILTERS_EXPRESSION))
                .auto_grow(2, 6)
                .submit_on_enter(false)
        });
        text.update(cx, |input, cx| {
            input.set_value(draft.text.clone(), window, cx);
            input.focus(window, cx);
        });
        let changes = cx.subscribe(&text, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        self.show_filters_box(
            FiltersBox::Edit(FilterEditor {
                draft,
                is_new,
                chat,
                text,
                _changes: changes,
            }),
            cx,
        );
    }

    fn change_filter_draft(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut RegexFilter)) {
        if let Some(FiltersBox::Edit(editor)) = self.dialogs.message_filters.as_mut() {
            f(&mut editor.draft);
            cx.notify();
        }
    }

    fn save_filter_draft(&mut self, cx: &mut Context<Self>) {
        let Some(FiltersBox::Edit(editor)) = self.dialogs.message_filters.as_ref() else {
            return;
        };
        let text = editor.text.read(cx).value().to_string();
        if text.is_empty() || check_pattern(&text).is_err() {
            return;
        }
        let filter = RegexFilter {
            text,
            ..editor.draft.clone()
        };
        let back = editor.chat;
        self.change_message_filters(cx, |rules| rules.put(filter));
        self.show_filters_box(FiltersBox::List(back), cx);
    }

    fn import_message_filters(&mut self, cx: &mut Context<Self>) {
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        match plan_import(current().rules(), &text) {
            Ok(import) => self.show_filters_box(FiltersBox::Import(Box::new(import)), cx),
            Err(err) => {
                let why = tr(match err {
                    ImportError::NotFilters => keys::Q_OXI_FILTERS_IMPORT_BAD,
                    ImportError::TooNew => keys::Q_OXI_FILTERS_IMPORT_NEW,
                    ImportError::NothingNew => keys::Q_OXI_FILTERS_IMPORT_SAME,
                });
                self.set_note(StatusNote::error(why));
                cx.notify();
            }
        }
    }

    fn copy_message_filters(&mut self, cx: &mut Context<Self>) {
        let engine = current();
        let usernames = engine
            .rules()
            .chats()
            .into_iter()
            .filter_map(|(dialog, ..)| {
                let session = self.session()?;
                let user = session.users.get(&dialog)?;
                (!user.username.is_empty()).then(|| (dialog, user.username.clone()))
            })
            .collect();
        cx.write_to_clipboard(ClipboardItem::new_string(export(
            engine.rules(),
            &usernames,
        )));
        self.set_note(StatusNote::info(tr(keys::Q_OXI_FILTERS_EXPORTED)));
        cx.notify();
    }

    /// A chat, user or channel of the rules by name; its number when this
    /// account does not know it.
    fn filter_dialog_name(&self, dialog: i64) -> String {
        self.session()
            .and_then(|session| {
                chat_ids_of(dialog)
                    .into_iter()
                    .find(|id| session.chats.contains_key(&id.0))
                    .map(|id| session.chat_title_for_id(id))
                    .or_else(|| session.user(dialog).map(|user| user.display_name()))
            })
            .unwrap_or_else(|| dialog.to_string())
    }

    /// Whether message filters or the user keep loaded messages out of the view of
    /// `chat`, and whether they show for now. `None`: no entry to offer.
    pub(super) fn hidden_messages_toggle(&self, chat: ChatId) -> Option<bool> {
        let session = self.session().filter(|s| s.filters.may_hide())?;
        if session.filters.shows_hidden(chat) {
            return Some(true);
        }
        let (shown, loaded) = self.shown_and_loaded(chat)?;
        (shown < loaded).then_some(false)
    }

    /// How many of the loaded messages of `chat` the rows built last show.
    fn shown_and_loaded(&self, chat: ChatId) -> Option<(usize, usize)> {
        let list = self.shown_history(chat)?;
        let shown = self
            .history
            .rows
            .iter()
            .flat_map(|row| row.messages())
            .filter(|message| message.chat_id == chat && list.get(&message.id.0).is_some())
            .count();
        Some((shown, list.len()))
    }

    /// Filters hide nearly all of a long loaded window: loading more by
    /// itself would run through the whole chat for rows that do not show.
    pub(super) fn filters_stop_paging(&self) -> bool {
        self.session()
            .filter(|session| session.filters.is_on())
            .and_then(|session| session.open_chat_id())
            .and_then(|chat| self.shown_and_loaded(chat))
            .is_some_and(|(shown, loaded)| loaded >= SPARSE_LOADED && shown < SPARSE_SHOWN)
    }

    pub(super) fn toggle_hidden_messages(&mut self, chat: ChatId, cx: &mut Context<Self>) {
        let session = match self.live.as_mut() {
            Some(live) => Some(&mut live.driver.session),
            None => self.demo_session.as_deref_mut(),
        };
        if let Some(session) = session {
            let show = !session.filters.shows_hidden(chat);
            session.show_hidden_messages(chat, show);
        }
        cx.notify();
    }

    /// In place of a history whose loaded messages are all hidden: says so,
    /// offers them, and goes on loading older ones.
    pub(super) fn all_hidden_pane(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let chat = self.session()?.open_chat_id()?;
        if !self.history.rows.is_empty() || self.hidden_messages_toggle(chat) != Some(false) {
            return None;
        }
        self.maybe_auto_load_older(cx);
        Some(
            div()
                .id("all-hidden")
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .p_6()
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr(keys::Q_OXI_FILTERS_ALL_HIDDEN)),
                )
                .child(
                    Button::new("all-hidden-show")
                        .label(tr(keys::Q_OXI_FILTERS_SHOW_HIDDEN))
                        .ghost()
                        .on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.toggle_hidden_messages(chat, cx)
                            }),
                        ),
                )
                .into_any_element(),
        )
    }

    /// The message menu's entries, while filters are on: write a filter
    /// from the message, hide or show its sender.
    pub(super) fn filter_menu_rows(
        &self,
        chat_id: ChatId,
        message: &HistoryMessage,
        cx: &mut Context<Self>,
    ) -> Vec<MenuRow> {
        let extended = self.message_ui.menu.extended();
        let shown = oxi::oxi::tools::prefs().add_filter.shows(extended);
        let Some(session) = self
            .session()
            .filter(|s| shown && s.filters.is_on() && !message.is_outgoing)
        else {
            return Vec::new();
        };
        let dialog = session.filter_dialog(chat_id);
        let mut rows = Vec::new();
        let content = effective_content(&message.content, message.ephemeral.as_ref());
        if let Some(text) = oxi::oxi::kept::editable_text(content) {
            rows.push(menu_row(
                FILTER_LIKE_THIS,
                IconName::ListFilter,
                "menu-filter-like-this",
                tr(keys::Q_OXI_FILTERS_FROM_MESSAGE),
                false,
                &self.frame.menu.items,
                cx,
                move |this, window, cx| {
                    this.close_message_menu();
                    let draft = RegexFilter::new(oxi::oxi::filters::literal_pattern(&text), None);
                    this.edit_message_filter(draft, true, Some(dialog), window, cx);
                },
            ));
        }
        if let Some(sender) = message.sender.map(sender_dialog).filter(|s| *s != dialog) {
            let banned = session.filters.engine().is_shadow_banned(sender);
            rows.push(menu_row(
                HIDE_SENDER,
                if banned {
                    IconName::Eye
                } else {
                    IconName::EyeOff
                },
                "menu-hide-sender",
                button_label(banned),
                false,
                &self.frame.menu.items,
                cx,
                move |this, _, cx| {
                    this.close_message_menu();
                    this.change_message_filters(cx, |rules| {
                        rules.set_shadow_banned(sender, !banned);
                    });
                    if !banned {
                        this.set_note(StatusNote::info(tr(keys::Q_OXI_FILTERS_SENDER_HIDDEN)));
                    }
                },
            ));
        }
        rows
    }

    /// The ids `seen` with the hidden messages among and right after them:
    /// they have no row to be seen in, and would keep the chat unread.
    pub(super) fn seen_with_hidden(&self, chat: ChatId, seen: Vec<MessageId>) -> Vec<MessageId> {
        let Some(session) = self
            .session()
            .filter(|s| s.filters.may_hide() && !s.filters.shows_hidden(chat))
        else {
            return seen;
        };
        let Some(list) = self.shown_history(chat) else {
            return seen;
        };
        let low = seen.iter().map(|id| id.0).min().unwrap_or(i64::MIN);
        let high = seen.iter().map(|id| id.0).max();
        let mut ids = seen;
        for message in list.range(low..).map(|(_, message)| message) {
            if session.message_hidden(message, Some(list)) {
                ids.push(message.id);
            } else if high.is_none_or(|high| message.id.0 > high) {
                break;
            }
        }
        ids.sort_by_key(|id| id.0);
        ids.dedup();
        ids
    }

    fn filter_row(
        &self,
        filter: &RegexFilter,
        checked: bool,
        chat: Option<i64>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = filter.id;
        let draft = filter.clone();
        let label: SharedString = filter.text.replace('\n', " ").into();
        let excluding = chat.filter(|_| filter.dialog_id.is_none());
        div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .pr_3()
            .child(
                Button::new(SharedString::from(format!("filter-{id}")))
                    .ghost()
                    .flex_1()
                    .min_w_0()
                    .h(px(40.))
                    .accessibility_label(label.clone())
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .child(label.clone()),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_message_filter(draft.clone(), false, chat, window, cx);
                    })),
            )
            .child(
                Switch::new(SharedString::from(format!("filter-on-{id}")))
                    .checked(checked)
                    .accessibility_label(label)
                    .on_click(cx.listener(move |this, &on: &bool, _, cx| {
                        this.change_message_filters(cx, |rules| match excluding {
                            Some(chat) => rules.set_excluded(chat, id, !on),
                            None => {
                                if let Some(filter) =
                                    rules.filters.iter_mut().find(|filter| filter.id == id)
                                {
                                    filter.enabled = on;
                                }
                            }
                        });
                    })),
            )
            .into_any_element()
    }

    fn filters_note(text: impl Into<SharedString>, cx: &App) -> AnyElement {
        div()
            .px_3()
            .py_1()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(text.into())
            .into_any_element()
    }

    fn filter_list(&self, rules: &Rules, chat: Option<i64>, cx: &mut Context<Self>) -> Div {
        let mut column = div()
            .debug_selector(|| "message-filters".into())
            .flex()
            .flex_col()
            .gap_4();
        if !rules.enabled {
            column = column.child(Self::filters_note(tr(keys::Q_OXI_FILTERS_OFF_NOTE), cx));
        } else if !rules.enabled_in_chats
            && chat.is_some_and(|dialog| !self.filter_dialog_is_channel(dialog))
        {
            column = column.child(Self::filters_note(
                tr(keys::Q_OXI_FILTERS_CHANNELS_ONLY_NOTE),
                cx,
            ));
        }
        let own: Vec<AnyElement> = rules
            .filters
            .iter()
            .filter(|filter| chat.is_some() && filter.dialog_id == chat)
            .map(|filter| self.filter_row(filter, filter.enabled, chat, cx))
            .collect();
        let shared: Vec<AnyElement> = rules
            .filters
            .iter()
            // A filter that is off everywhere has nothing to except.
            .filter(|filter| filter.dialog_id.is_none() && (chat.is_none() || filter.enabled))
            .map(|filter| {
                let checked =
                    chat.map_or(filter.enabled, |chat| !rules.is_excluded(chat, filter.id));
                self.filter_row(filter, checked, chat, cx)
            })
            .collect();
        let chats: Vec<AnyElement> = rules
            .chats()
            .into_iter()
            .filter(|_| chat.is_none())
            .map(|(dialog, filters, excluded)| {
                link_row(
                    SharedString::from(format!("filter-chat-{dialog}")),
                    self.filter_dialog_name(dialog),
                    Some((filters + excluded).to_string().into()),
                    cx.listener(move |this, _, _, cx| {
                        this.show_filters_box(FiltersBox::List(Some(dialog)), cx);
                    }),
                    cx,
                )
            })
            .collect();
        let senders: Vec<AnyElement> = rules
            .shadow_banned
            .iter()
            .filter(|_| chat.is_none())
            .map(|&sender| {
                let name = self.filter_dialog_name(sender);
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .px_3()
                    .min_h(px(40.))
                    .child(div().flex_1().min_w_0().truncate().text_sm().child(name))
                    .child(
                        Button::new(SharedString::from(format!("filter-sender-{sender}")))
                            .label(tr(keys::Q_OXI_FILTERS_SHOW_SENDER))
                            .ghost()
                            .small()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.change_message_filters(cx, |rules| {
                                    rules.set_shadow_banned(sender, false);
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();
        if own.is_empty() && shared.is_empty() && chats.is_empty() && senders.is_empty() {
            column = column.child(Self::filters_note(tr(keys::Q_OXI_FILTERS_EMPTY), cx));
        }
        let shared_title = tr(if chat.is_some() {
            keys::Q_OXI_FILTERS_SHARED_HERE
        } else {
            keys::Q_OXI_FILTERS_SHARED
        });
        let shared_note = (chat.is_some() && !shared.is_empty())
            .then(|| Self::filters_note(tr(keys::Q_OXI_FILTERS_SHARED_HERE_ABOUT), cx));
        for (title, rows) in [
            (tr(keys::Q_OXI_FILTERS_THIS_CHAT), own),
            (
                shared_title,
                shared.into_iter().chain(shared_note).collect(),
            ),
            (tr(keys::Q_OXI_FILTERS_CHATS), chats),
            (tr(keys::Q_OXI_FILTERS_HIDDEN_SENDERS), senders),
        ] {
            if !rows.is_empty() {
                column = column.child(group(Some(title), rows));
            }
        }
        column
    }

    fn filter_dialog_is_channel(&self, dialog: i64) -> bool {
        self.session().is_some_and(|session| {
            chat_ids_of(dialog)
                .iter()
                .filter_map(|id| session.chats.get(&id.0))
                .any(|chat| chat.is_channel())
        })
    }

    fn filter_list_footer(&self, rules: &Rules, chat: Option<i64>, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap_2()
            .when(chat.is_none(), |row| {
                row.child(
                    Button::new("filters-import")
                        .label(tr(keys::Q_OXI_FILTERS_IMPORT))
                        .ghost()
                        .on_click(cx.listener(|this, _, _, cx| this.import_message_filters(cx))),
                )
                .when(!rules.filters.is_empty(), |row| {
                    row.child(
                        Button::new("filters-export")
                            .label(tr(keys::Q_OXI_FILTERS_EXPORT))
                            .ghost()
                            .on_click(cx.listener(|this, _, _, cx| this.copy_message_filters(cx))),
                    )
                    .child(
                        Button::new("filters-clear")
                            .label(tr(keys::Q_OXI_FILTERS_CLEAR))
                            .ghost()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_filters_box(FiltersBox::Clear, cx);
                            })),
                    )
                })
            })
            .child(
                Button::new("filters-add")
                    .label(tr(keys::Q_OXI_FILTERS_ADD))
                    .primary()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_message_filter(
                            RegexFilter::new("", chat),
                            true,
                            chat,
                            window,
                            cx,
                        );
                    })),
            )
    }

    fn filter_editor_body(&self, editor: &FilterEditor, cx: &mut Context<Self>) -> Div {
        let text = editor.text.read(cx).value().to_string();
        let problem = check_pattern(&text).err();
        let check = |id: &'static str,
                     label: String,
                     checked: bool,
                     set: fn(&mut RegexFilter, bool),
                     cx: &mut Context<Self>| {
            Checkbox::new(id)
                .label(label)
                .checked(checked)
                .on_click(cx.listener(move |this, &on: &bool, _, cx| {
                    this.change_filter_draft(cx, |draft| set(draft, on));
                }))
        };
        let draft = &editor.draft;
        div()
            .debug_selector(|| "message-filter-editor".into())
            .flex()
            .flex_col()
            .gap_3()
            .child(Textarea::new(&editor.text).aria_label(tr(keys::Q_OXI_FILTERS_EXPRESSION)))
            .when_some(problem, |column, error| {
                column.child(div().text_xs().text_color(cx.theme().danger).child(tr_with(
                    keys::Q_OXI_FILTERS_BAD_EXPRESSION,
                    &[("error", &error)],
                )))
            })
            .child(check(
                "filter-enabled",
                tr(keys::Q_OXI_FILTERS_ENABLED).into(),
                draft.enabled,
                |draft, on| draft.enabled = on,
                cx,
            ))
            .child(check(
                "filter-ignore-case",
                tr(keys::Q_OXI_FILTERS_IGNORE_CASE).into(),
                draft.case_insensitive,
                |draft, on| draft.case_insensitive = on,
                cx,
            ))
            .child(check(
                "filter-reversed",
                tr(keys::Q_OXI_FILTERS_REVERSED).into(),
                draft.reversed,
                |draft, on| draft.reversed = on,
                cx,
            ))
            .when_some(editor.chat, |column, chat| {
                let name = self.filter_dialog_name(chat);
                column.child(
                    Checkbox::new("filter-only-here")
                        .label(tr_with(keys::Q_OXI_FILTERS_ONLY_HERE, &[("chat", &name)]))
                        .checked(draft.dialog_id.is_some())
                        .on_click(cx.listener(move |this, &on: &bool, _, cx| {
                            this.change_filter_draft(cx, |draft| {
                                draft.dialog_id = on.then_some(chat);
                            });
                        })),
                )
            })
    }

    fn filter_editor_footer(&self, editor: &FilterEditor, cx: &mut Context<Self>) -> Div {
        let text = editor.text.read(cx).value().to_string();
        let ready = !text.is_empty() && check_pattern(&text).is_ok();
        let (id, back) = (editor.draft.id, editor.chat);
        div()
            .flex()
            .justify_end()
            .gap_2()
            .when(!editor.is_new, |row| {
                row.child(
                    Button::new("filter-delete")
                        .label(tr(keys::BOX_DELETE))
                        .danger()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.change_message_filters(cx, |rules| rules.remove(id));
                            this.show_filters_box(FiltersBox::List(back), cx);
                        })),
                )
            })
            .child(self.filters_back_button(back, cx))
            .child(
                Button::new("filter-save")
                    .label(tr(keys::SETTINGS_SAVE))
                    .primary()
                    .disabled(!ready)
                    .on_click(cx.listener(|this, _, _, cx| this.save_filter_draft(cx))),
            )
    }

    fn filters_back_button(&self, to: Option<i64>, cx: &mut Context<Self>) -> Button {
        Button::new("filters-back")
            .label(tr(keys::CREATE_GROUP_BACK))
            .ghost()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.show_filters_box(FiltersBox::List(to), cx);
            }))
    }

    fn filters_box_parts(&self, screen: &FiltersBox, cx: &mut Context<Self>) -> (String, Div, Div) {
        let engine = current();
        let rules = engine.rules();
        let confirm = |id: &'static str, label: &'static str| Button::new(id).label(label);
        match screen {
            FiltersBox::List(chat) => {
                let title = match chat {
                    Some(chat) => tr_with(
                        keys::Q_OXI_FILTERS_CHAT_TITLE,
                        &[("chat", &self.filter_dialog_name(*chat))],
                    ),
                    None => tr(keys::Q_OXI_SEC_FILTERS).to_owned(),
                };
                (
                    title,
                    self.filter_list(rules, *chat, cx),
                    self.filter_list_footer(rules, *chat, cx),
                )
            }
            FiltersBox::Edit(editor) => (
                tr(if editor.is_new {
                    keys::Q_OXI_FILTERS_ADD
                } else {
                    keys::Q_OXI_FILTERS_EDIT
                })
                .to_owned(),
                self.filter_editor_body(editor, cx),
                self.filter_editor_footer(editor, cx),
            ),
            FiltersBox::Import(import) => {
                let lines = [
                    (keys::Q_OXI_FILTERS_IMPORT_ADDED, import.added.len()),
                    (keys::Q_OXI_FILTERS_IMPORT_CHANGED, import.changed.len()),
                    (keys::Q_OXI_FILTERS_IMPORT_REMOVED, import.removed.len()),
                    (
                        keys::Q_OXI_FILTERS_IMPORT_EXCEPTIONS,
                        import.excluded.len() + import.included.len(),
                    ),
                ];
                let body = div().flex().flex_col().gap_1().text_sm().children(
                    lines
                        .into_iter()
                        .filter(|(_, count)| *count > 0)
                        .map(|(key, count)| tr_with(key, &[("count", &count.to_string())])),
                );
                let plan = import.clone();
                let footer = div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(self.filters_back_button(None, cx))
                    .child(
                        confirm("filters-import-ok", tr(keys::Q_OXI_FILTERS_IMPORT_OK))
                            .primary()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let plan = plan.clone();
                                this.change_message_filters(cx, |rules| plan.apply(rules));
                                this.show_filters_box(FiltersBox::List(None), cx);
                            })),
                    );
                (
                    tr(keys::Q_OXI_FILTERS_IMPORT_TITLE).to_owned(),
                    body,
                    footer,
                )
            }
            FiltersBox::Clear => (
                tr(keys::Q_OXI_FILTERS_CLEAR).to_owned(),
                div().text_sm().child(tr(keys::Q_OXI_FILTERS_CLEAR_ASK)),
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(self.filters_back_button(None, cx))
                    .child(
                        confirm("filters-clear-ok", tr(keys::BOX_DELETE))
                            .danger()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.change_message_filters(cx, Rules::clear_filters);
                                this.show_filters_box(FiltersBox::List(None), cx);
                            })),
                    ),
            ),
        }
    }

    fn build_message_filters_dialog(
        app: &Entity<OxiApp>,
        shell: &Entity<OxiShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            OxiShell::on_close_kind(app, shell, DialogKind::MessageFilters, |this, _, cx| {
                this.close_message_filters(cx);
            });
        app.update(cx, |this, cx| {
            let dialog = dialog.overlay(true).w(px(BOX_WIDTH)).on_close(on_close);
            let Some(screen) = this.dialogs.message_filters.as_ref() else {
                return dialog;
            };
            let (title, body, footer) = this.filters_box_parts(screen, cx);
            dialog
                .title(dialog_title(title))
                .content(one_shot_dialog_content(body.into_any_element()))
                .footer(footer)
        })
    }
}

super::shell::register_dialogs! {
    /// The message filters: lists, editor, import.
    MessageFilters => DialogSpec::new(
        3954,
        |app| app.dialogs.message_filters.is_some(),
        OxiApp::build_message_filters_dialog,
    )
    .close(|app, _, cx| app.close_message_filters(cx)),
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "oxi_filters_tests.rs"]
mod tests;
