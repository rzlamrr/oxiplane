//! Message shots: the selected messages as a picture, on the chat's
//! wallpaper or on nothing, to copy or to save. The box previews exactly
//! what the picture holds; `shot_picture` reads it back.
#![deny(clippy::indexing_slicing)]

use super::shot_picture::{self, CARD_TAG, ShotFrame};
use crate::ui::app::OxiApp;
use crate::ui::conversation::day_separator;
use crate::ui::conversation::row_build::RowBuild;
use crate::ui::conversation::row_chrome::ChromeInputs;
use crate::ui::history::CornerActions;
use crate::ui::history_anchor::HistoryMeasure;
use crate::ui::history_row::HistoryRow;
use crate::ui::shell::{DialogKind, OxiShell};
use crate::ui::status_note::StatusNote;
use crate::ui::wallpaper::paint_wallpaper;
use crate::ui::wallpaper_cache::Slot;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::*;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::*;
use oxi::bubble_layout::HistoryWidth;
use oxi::ids::{ChatId, MessageId};
use oxi::lang::{Key, keys, tr};
use oxi::oxi::tools::{self, ToolPrefs};
use oxi::state::HistoryMessage;
use oxi::telegram::envelope::MessageContent;
use oxi::text::{TextEntity, TextEntityKind};

/// The card's width: a history just wide enough for a whole bubble beside a
/// sender photo.
const CARD_WIDTH: f32 = 600.;
/// What the box takes around the card: its title, the options, the buttons.
const BOX_CHROME: f32 = 330.;
/// One wallpaper picture covers at most this much of a tall card; the next
/// repeats it. A picture of the whole card could pass the GPU's limit.
const WALLPAPER_STEP: f32 = 1600.;

/// The open box: what it pictures, and where the card is drawn.
pub(in crate::ui) struct MessageShot {
    chat_id: ChatId,
    ids: Vec<MessageId>,
    frame: ShotFrame,
}

/// What becomes of the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShotTarget {
    Clipboard,
    File,
}

struct ShotOption {
    id: &'static str,
    title: Key,
    get: fn(&ToolPrefs) -> bool,
    set: fn(&mut ToolPrefs, bool),
}

const OPTIONS: [ShotOption; 5] = [
    ShotOption {
        id: "message-shot-background",
        title: keys::Q_OXI_SHOT_BACKGROUND,
        get: |prefs| prefs.shot_background,
        set: |prefs, on| prefs.shot_background = on,
    },
    ShotOption {
        id: "message-shot-date",
        title: keys::Q_OXI_SHOT_DATE,
        get: |prefs| prefs.shot_date,
        set: |prefs, on| prefs.shot_date = on,
    },
    ShotOption {
        id: "message-shot-reactions",
        title: keys::Q_OXI_SHOT_REACTIONS,
        get: |prefs| prefs.shot_reactions,
        set: |prefs, on| prefs.shot_reactions = on,
    },
    ShotOption {
        id: "message-shot-header",
        title: keys::Q_OXI_SHOT_HEADER,
        get: |prefs| prefs.shot_header,
        set: |prefs, on| prefs.shot_header = on,
    },
    ShotOption {
        id: "message-shot-spoilers",
        title: keys::Q_OXI_SHOT_SPOILERS,
        get: |prefs| prefs.shot_spoilers,
        set: |prefs, on| prefs.shot_spoilers = on,
    },
];

/// The copy of `message` a shot draws.
fn prepared(mut message: HistoryMessage, prefs: &ToolPrefs) -> HistoryMessage {
    if !prefs.shot_reactions
        && let Some(info) = message.interaction_info.as_mut()
    {
        info.reactions = None;
    }
    // A shot shows messages, not buttons to press.
    message.reply_markup = None;
    if prefs.shot_spoilers {
        reveal(&mut message.content);
        if let Some(ephemeral) = message.ephemeral.as_mut() {
            reveal(&mut ephemeral.content);
        }
    }
    message
}

fn reveal(content: &mut MessageContent) {
    let plain = |entities: &mut Vec<TextEntity>| {
        entities.retain(|entity| entity.kind != TextEntityKind::Spoiler);
    };
    match content {
        MessageContent::Text(text) => plain(&mut text.entities),
        MessageContent::Photo(photo) => {
            photo.has_spoiler = false;
            plain(&mut photo.caption_entities);
        }
        MessageContent::Video(video) => {
            video.has_spoiler = false;
            plain(&mut video.caption_entities);
        }
        MessageContent::Animation(clip) => {
            clip.has_spoiler = false;
            plain(&mut clip.caption_entities);
        }
        MessageContent::Document(document) => plain(&mut document.caption_entities),
        MessageContent::Audio(audio) => plain(&mut audio.caption_entities),
        MessageContent::VoiceNote(voice) => plain(&mut voice.caption_entities),
        _ => {}
    }
}

/// The name a saved shot starts with.
fn file_name(unix: i64) -> String {
    let time = oxi::local_time::civil_local(unix);
    format!(
        "messages_{:04}-{:02}-{:02}_{:02}-{:02}-{:02}.png",
        time.year,
        time.month,
        time.day,
        time.hour,
        time.minute,
        unix.rem_euclid(60)
    )
}

impl OxiApp {
    /// Open the box over the selection. The selection ends: its checks and
    /// tint would be part of the picture.
    pub(in crate::ui) fn open_message_shot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.forward_draft() else {
            return;
        };
        let chat_id = draft.from_chat_id;
        if !self.selection_shootable(chat_id) {
            return;
        }
        let mut ids = draft.message_ids;
        ids.sort_by_key(|id| id.0);
        self.end_selection(window, cx);
        self.chat_ui.message_shot = Some(MessageShot {
            chat_id,
            ids,
            frame: ShotFrame::default(),
        });
        cx.notify();
    }

    fn close_message_shot(&mut self, cx: &mut Context<Self>) {
        self.chat_ui.message_shot = None;
        cx.notify();
    }

    /// The rows of the shot, as the chat groups them.
    fn shot_rows(&self, shot: &MessageShot, prefs: &ToolPrefs) -> Vec<HistoryRow> {
        let Some(session) = self.session() else {
            return Vec::new();
        };
        let messages: Vec<HistoryMessage> = shot
            .ids
            .iter()
            .filter_map(|id| session.loaded_message(shot.chat_id, *id))
            .map(|message| prepared(message.clone(), prefs))
            .collect();
        let chat = session.chats.get(&shot.chat_id.0);
        let sender_name = chat.map(|chat| chat.title.clone()).unwrap_or_default();
        let media_roots = self.media_display_roots();
        let chrome = ChromeInputs {
            session: Some(session),
            chat,
            sender_name: &sender_name,
            media_roots: &media_roots,
            wide: false,
            posts: self.shape().post_look(),
            thread: None,
        };
        let build = RowBuild {
            chrome: &chrome,
            epoch: self.chrome_mark().epoch,
            highlight: None,
            unread_anchor: None,
            is_secret: false,
        };
        let (mut rows, _) = self.build_rows(messages, Default::default(), None, &build);
        if !prefs.shot_header {
            for row in &mut rows {
                let mut chrome = row.chrome().clone();
                if let Some(sender) = chrome.sender.as_mut() {
                    sender.status = None;
                }
                row.set_chrome(chrome);
            }
        }
        rows
    }

    /// The card: the picture, as it is previewed and read back.
    fn shot_card(
        &self,
        shot: &MessageShot,
        prefs: &ToolPrefs,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The rows are laid out for the card, not for the chat's own pane.
        let measure = self
            .history
            .measure
            .replace(HistoryMeasure::Seeded(HistoryWidth::new(f32::from(width))));
        let palette = self.history.palette.get();
        let rows = self.shot_rows(shot, prefs);
        let mut lines = Vec::with_capacity(rows.len());
        for (ix, row) in rows.iter().enumerate() {
            if prefs.shot_date
                && let Some(label) = row.day_label()
            {
                lines.push(crate::ui::chat_palette::with_palette(
                    palette,
                    false,
                    || day_separator(label, cx).into_any_element(),
                ));
            }
            let outgoing = crate::ui::chat_palette::row_is_outgoing(row);
            let body = crate::ui::chat_palette::with_palette(palette, outgoing, || {
                let joins = crate::ui::history_row::Joins::of(&rows, ix);
                self.render_history_row_body(row, joins, CornerActions::absent(), false, cx)
            });
            lines.push(div().w_full().child(body).into_any_element());
        }
        self.history.measure.set(measure);
        let bounds = shot.frame.card.clone();
        let height = f32::from(bounds.get().size.height);
        div()
            .id("message-shot-card")
            .a11y_tag(CARD_TAG)
            .relative()
            .w(width)
            .children(
                prefs
                    .shot_background
                    .then(|| self.shot_backdrop(shot.chat_id, height, cx)),
            )
            .child(
                canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px(px(self.shape().message_side_margin))
                    .py_3()
                    .children(lines),
            )
            // A preview: nothing in it is pressed or hovered.
            .child(
                div()
                    .id("message-shot-cover")
                    .absolute()
                    .inset_0()
                    .block_mouse_except_scroll(),
            )
            .into_any_element()
    }

    /// The chat's wallpaper under a card `height` tall, else the theme's
    /// background.
    fn shot_backdrop(&self, chat_id: ChatId, height: f32, cx: &mut Context<Self>) -> AnyElement {
        let look = self.chat_look(Some(chat_id.0), cx);
        let dimming = if cx.theme().is_dark() {
            look.dimming
        } else {
            0
        };
        let steps = (height / WALLPAPER_STEP).ceil().max(1.) as usize;
        let ground = div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .bg(cx.theme().background);
        let Some(wallpaper) = look.wallpaper else {
            return ground.into_any_element();
        };
        if steps == 1 {
            return paint_wallpaper(ground, Some(&wallpaper), dimming, Slot::Preview)
                .into_any_element();
        }
        ground
            .children((0..steps).map(|step| {
                let area = div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(step as f32 * WALLPAPER_STEP))
                    .h(px(WALLPAPER_STEP));
                paint_wallpaper(area, Some(&wallpaper), dimming, Slot::Preview)
            }))
            .into_any_element()
    }

    fn export_shot(&mut self, target: ShotTarget, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shot) = self.chat_ui.message_shot.as_ref() else {
            return;
        };
        let frame = shot.frame.clone();
        // The window draws the card, so this waits until nothing holds the
        // app.
        self.spawn_scoped_in(window, cx, async move |app, cx| {
            let picture = cx
                .update(|window, cx| shot_picture::take(&frame, window, cx))
                .ok()
                .flatten();
            let Some(picture) = picture else {
                let _ = app.update(cx, |this, cx| {
                    this.note_shot(Err(keys::Q_OXI_SHOT_FAILED), cx);
                });
                return;
            };
            let png = cx.background_spawn(async move { shot_picture::png(picture) });
            match target {
                ShotTarget::Clipboard => {
                    let copied = match png.await {
                        Some(bytes) => {
                            let image = Image::from_bytes(ImageFormat::Png, bytes);
                            let item = ClipboardItem::new_image(&image);
                            let _ = app.update_in(cx, |this, window, cx| {
                                cx.write_to_clipboard(item);
                                this.close_message_shot(cx);
                                this.close_kit_dialog_if_done(DialogKind::MessageShot, window, cx);
                            });
                            Ok(keys::Q_OXI_SHOT_COPIED)
                        }
                        None => Err(keys::Q_OXI_SHOT_FAILED),
                    };
                    let _ = app.update(cx, |this, cx| this.note_shot(copied, cx));
                }
                ShotTarget::File => {
                    let dir = oxi::media_viewer::downloads_dir().unwrap_or_else(|| ".".into());
                    let name = file_name(oxi::local_time::now_unix());
                    let picker = cx.update(|_, cx| cx.prompt_for_new_path(&dir, Some(&name)));
                    let Ok(picker) = picker else { return };
                    let Ok(Ok(Some(path))) = picker.await else {
                        return;
                    };
                    let bytes = png.await;
                    let written = cx
                        .background_spawn(async move {
                            bytes.is_some_and(|bytes| std::fs::write(&path, bytes).is_ok())
                        })
                        .await;
                    let saved = if written {
                        Ok(keys::Q_OXI_SHOT_SAVED)
                    } else {
                        Err(keys::Q_OXI_SHOT_FAILED)
                    };
                    let _ = app.update(cx, |this, cx| this.note_shot(saved, cx));
                }
            }
        })
        .detach();
    }

    fn note_shot(&mut self, outcome: Result<Key, Key>, cx: &mut Context<Self>) {
        self.set_note(match outcome {
            Ok(done) => StatusNote::info(tr(done)),
            Err(failed) => StatusNote::error(tr(failed)),
        });
        cx.notify();
    }

    fn build_message_shot_dialog(
        app: &Entity<OxiApp>,
        shell: &Entity<OxiShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            OxiShell::on_close_kind(app, shell, DialogKind::MessageShot, |this, _, cx| {
                this.close_message_shot(cx);
            });
        app.update(cx, |this, cx| {
            let Some(shot) = this.chat_ui.message_shot.as_ref() else {
                return dialog.on_close(on_close);
            };
            let prefs = tools::prefs();
            let card = this.shot_card(shot, &prefs, px(CARD_WIDTH), cx);
            let options = OPTIONS.iter().map(|option| {
                let set = option.set;
                Checkbox::new(option.id)
                    .label(tr(option.title))
                    .checked((option.get)(&prefs))
                    .on_click(cx.listener(move |this, &on, _, cx| {
                        this.set_tool_prefs(cx, |prefs| set(prefs, on));
                    }))
            });
            let options = div()
                .flex()
                .flex_wrap()
                .gap_x_5()
                .gap_y_2()
                .children(options);
            let buttons = div()
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("message-shot-save")
                        .label(tr(keys::SETTINGS_SAVE))
                        .ghost()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.export_shot(ShotTarget::File, window, cx);
                        })),
                )
                .child(
                    Button::new("message-shot-copy")
                        .label(tr(keys::MAC_MENU_COPY))
                        .primary()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.export_shot(ShotTarget::Clipboard, window, cx);
                        })),
                );
            let scroll = shot.frame.scroll.clone();
            let body = std::cell::Cell::new(Some((card, options, buttons)));
            dialog
                .overlay(true)
                .width(px(CARD_WIDTH + 48.))
                .title(crate::ui::shell::dialog_title(tr(keys::Q_OXI_SHOT_TITLE)))
                .content(move |content, window, _| {
                    let Some((card, options, buttons)) = body.take() else {
                        return content;
                    };
                    let room = (window.viewport_size().height - px(BOX_CHROME)).max(px(120.));
                    content.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(
                                div()
                                    .id("message-shot-preview")
                                    .w_full()
                                    .max_h(room)
                                    .overflow_y_scroll()
                                    .track_scroll(&scroll)
                                    .child(card),
                            )
                            .child(options)
                            .child(buttons),
                    )
                })
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    /// The selected messages as a picture.
    MessageShot => DialogSpec::new(
        3953,
        |app| app.chat_ui.message_shot.is_some(),
        OxiApp::build_message_shot_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_message_shot(cx)),
}
