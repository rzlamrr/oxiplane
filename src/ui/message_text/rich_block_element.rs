//! Methods moved out of `message_text.rs` to keep files under 1000 lines.

use super::*;
use oxi::lang::{keys, tr, tr_with};
use std::cell::Cell;

/// Overrides the server's initial disclosure state, for one chat visit.
#[derive(Default)]
pub(in crate::ui) struct RichFolds(std::collections::HashSet<(MessageId, usize)>);

impl RichFolds {
    fn is_open(&self, key: (MessageId, usize), default_open: bool) -> bool {
        default_open ^ self.0.contains(&key)
    }

    fn toggle(&mut self, key: (MessageId, usize)) {
        if !self.0.remove(&key) {
            self.0.insert(key);
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::ui) struct RichRenderContext<'a> {
    pub folds: &'a RichFolds,
    pub files: &'a oxi::state::FileMap,
    pub downloading: &'a oxi::state::DownloadIntents,
    pub roots: &'a [PathBuf],
    pub width: i32,
}

/// M2: one `RichBlock` as an element. `None` for invisible/unsupported
/// blocks (`pageBlockAnchor`, unknown types) — parsed, never rendered as
/// fake content.
#[allow(clippy::too_many_arguments)]
pub(in crate::ui) fn rich_block_element(
    pieces: &Cell<u64>,
    index: usize,
    block: &RichBlock,
    msg_key: (i64, u64),
    chat_id: ChatId,
    message_id: MessageId,
    revealed: &super::revealed::Revealed,
    history: Option<&RichRenderContext<'_>>,
    // Settings → Appearance: message font size.
    font: Pixels,
    cx: &mut Context<OxiApp>,
) -> Option<AnyElement> {
    let row_id = msg_key.1;
    match block {
        RichBlock::Paragraph {
            text,
            entities,
            buttons,
        } => {
            let mut col = div()
                .id(format!("rich-para-{row_id}-{index}"))
                .flex()
                .flex_col()
                .gap_1();
            if !text.is_empty() {
                let part = RichPart {
                    pieces,
                    block: index,
                    part: 0,
                };
                col = col.child(rich_part_line(
                    part, text, entities, msg_key, revealed, font, cx,
                ));
            }
            for (button_index, button) in buttons.iter().enumerate() {
                col = col.child(
                    div()
                        .id(format!("rich-para-btn-{row_id}-{index}-{button_index}"))
                        .flex()
                        .child(
                            inline_keyboard_button(
                                chat_id,
                                message_id,
                                index,
                                button_index,
                                button,
                                None,
                                false,
                                cx,
                            )
                            .flex_1(),
                        ),
                );
            }
            Some(col.into_any_element())
        }
        RichBlock::Heading {
            level,
            text,
            entities,
        } => {
            let heading = div()
                .id(format!("rich-heading-{row_id}-{index}"))
                .font_semibold();
            let heading = match level {
                1 => heading.text_xl(),
                2 => heading.text_lg(),
                _ => heading.text_base(),
            };
            Some(
                heading
                    .child(rich_part_line(
                        RichPart {
                            pieces,
                            block: index,
                            part: 0,
                        },
                        text,
                        entities,
                        msg_key,
                        revealed,
                        font,
                        cx,
                    ))
                    .into_any_element(),
            )
        }
        RichBlock::List { ordered, items } => {
            // A list reads in the direction of its first item with text, so
            // a Hebrew list carries its bullets and numbers on the right
            // (".1" as a right-to-left reader writes "1.").
            let rtl = items
                .iter()
                .map(|item| item.text.as_str())
                .find(|text| !text.trim().is_empty())
                .is_some_and(oxi::text::is_rtl_text);
            let mut col = div()
                .id(format!("rich-list-{row_id}-{index}"))
                .flex()
                .flex_col()
                .gap_1();
            for (item_index, item) in items.iter().enumerate() {
                let marker = match item.checked {
                    Some(true) => "☑",
                    Some(false) => "☐",
                    None if !item.label.is_empty() => &item.label,
                    None if *ordered => &format!("{}.", item_index + 1),
                    None => "•",
                };
                col = col.child(
                    div()
                        .id(format!("rich-list-item-{row_id}-{index}-{item_index}"))
                        .flex()
                        .gap_2()
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(div().text_size(font).child(if rtl {
                            format!("\u{200F}{marker}")
                        } else {
                            marker.to_string()
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .when(rtl, |this| this.flex().justify_end())
                                .child(rich_part_line(
                                    RichPart {
                                        pieces,
                                        block: index,
                                        part: item_index,
                                    },
                                    &item.text,
                                    &item.entities,
                                    msg_key,
                                    revealed,
                                    font,
                                    cx,
                                )),
                        ),
                );
            }
            Some(col.into_any_element())
        }
        RichBlock::Collapsible {
            header,
            header_entities,
            body,
            body_entities,
            body_blocks,
            open,
        } => {
            let part = |part| RichPart {
                pieces,
                block: index,
                part,
            };
            let header_line = rich_part_line(
                part(0),
                header,
                header_entities,
                msg_key,
                revealed,
                font,
                cx,
            );
            let key = (message_id, index);
            let expanded = history.is_none_or(|history| history.folds.is_open(key, *open));
            let mut header_row = div()
                .id(format!("rich-toggle-{row_id}-{index}"))
                .flex()
                .w_full()
                .items_center()
                .gap_1()
                .font_semibold()
                .child(div().flex_1().min_w_0().child(header_line));
            if history.is_some() {
                header_row =
                    header_row
                        .role(Role::Button)
                        .aria_expanded(expanded)
                        .tab_index(0)
                        .cursor_pointer()
                        .rounded_sm()
                        .hover(|style| style.bg(fill_muted()))
                        // The history row's press can start a drag-selection
                        // and rebuild the row before the button's release.
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, event, _, cx| {
                            if !super::super::selectable_text::was_drag(event)
                                && this.chat_ui.made_for() == Some(chat_id)
                            {
                                this.chat_ui.rich_folds.toggle(key);
                                // The virtual history caches row heights. A
                                // fold changes only this row, not the history.
                                if let Some(ix) = this
                                    .history
                                    .rows
                                    .iter()
                                    .position(|row| row.first_id() == Some(message_id))
                                {
                                    this.history.scroller.update(cx, |state, cx| {
                                        let _ = state.remeasure_items(ix..ix + 1, cx);
                                    });
                                }
                                cx.notify();
                            }
                        }))
                        .child(div().flex_shrink_0().px_2().py_1().text_sm().child(tr(
                            if expanded {
                                keys::Q_MISC_SHOW_LESS
                            } else {
                                keys::Q_MISC_SHOW_MORE
                            },
                        )));
            }
            let mut section = div()
                .id(format!("rich-details-{row_id}-{index}"))
                .flex()
                .flex_col()
                .gap_1()
                .min_w_0()
                .border_l_2()
                .border_color(accent())
                .pl_2()
                .child(header_row);
            if expanded {
                let mut content = div().flex().flex_col().gap_2().min_w_0();
                if body_blocks.is_empty() {
                    content = content.child(rich_part_line(
                        part(1),
                        body,
                        body_entities,
                        msg_key,
                        revealed,
                        font,
                        cx,
                    ));
                } else {
                    let mut child_index = index + 1;
                    let nested_history = history.map(|history| RichRenderContext {
                        width: (history.width - 12).max(1),
                        ..*history
                    });
                    for child in body_blocks {
                        if let Some(element) = rich_block_element(
                            pieces,
                            child_index,
                            child,
                            msg_key,
                            chat_id,
                            message_id,
                            revealed,
                            nested_history.as_ref(),
                            font,
                            cx,
                        ) {
                            content = content.child(element);
                        }
                        child_index += child.block_span();
                    }
                }
                section = section.child(content);
            }
            Some(section.into_any_element())
        }
        RichBlock::Document {
            file_name, caption, ..
        } => {
            let mut col = div()
                .id(format!("rich-document-{row_id}-{index}"))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_sm().child("📄"))
                        .child(div().text_sm().font_medium().child(file_name.clone())),
                );
            if !caption.is_empty() {
                col = col.child(div().text_xs().child(caption.clone()));
            }
            Some(col.into_any_element())
        }
        RichBlock::Photo { caption, .. } => {
            if let Some(element) = history.and_then(|history| {
                super::rich_media::single(block, index, chat_id, message_id, history, cx)
            }) {
                return Some(element);
            }
            Some(rich_media_tile(row_id, index, "photo", "📷", caption))
        }
        RichBlock::Video { caption, .. } => {
            if let Some(element) = history.and_then(|history| {
                super::rich_media::single(block, index, chat_id, message_id, history, cx)
            }) {
                return Some(element);
            }
            Some(rich_media_tile(row_id, index, "video", "🎬", caption))
        }
        RichBlock::Collage { blocks, caption } => {
            if let Some(element) = history.and_then(|history| {
                super::rich_media::collage(blocks, caption, index, chat_id, message_id, history, cx)
            }) {
                return Some(element);
            }
            let mut column = div().flex().flex_col().gap_1();
            let mut child_index = index + 1;
            for child in blocks {
                column = column.children(rich_block_element(
                    pieces,
                    child_index,
                    child,
                    msg_key,
                    chat_id,
                    message_id,
                    revealed,
                    history,
                    font,
                    cx,
                ));
                child_index += child.block_span();
            }
            Some(
                column
                    .when(!caption.is_empty(), |this| {
                        this.child(div().text_sm().child(caption.clone()))
                    })
                    .into_any_element(),
            )
        }
        RichBlock::Table { rows } => {
            // Compact bordered grid: hairline dividers, tight cell padding,
            // header row (row 0 — matches rich.rs serialize `is_header`)
            // in semibold on a muted band.
            let border = cx.theme().border;
            let mut table = div()
                .id(format!("rich-table-{row_id}-{index}"))
                .flex()
                .flex_col()
                .border_1()
                .border_color(border)
                .rounded_md()
                .overflow_hidden();
            for (row_index, row) in rows.iter().enumerate() {
                let mut line = div()
                    .id(format!("rich-table-row-{row_id}-{index}-{row_index}"))
                    .flex();
                if row_index > 0 {
                    line = line.border_t_1().border_color(border);
                }
                for (cell_index, cell) in row.iter().enumerate() {
                    let mut cell_div = div()
                        .id(format!(
                            "rich-table-cell-{row_id}-{index}-{row_index}-{cell_index}"
                        ))
                        .flex_1()
                        .px_2()
                        .py_1()
                        .text_sm()
                        .child(cell.clone());
                    if cell_index > 0 {
                        cell_div = cell_div.border_l_1().border_color(border);
                    }
                    if row_index == 0 {
                        cell_div = cell_div.font_semibold().bg(fill_muted());
                    }
                    line = line.child(cell_div);
                }
                table = table.child(line);
            }
            Some(table.into_any_element())
        }
        RichBlock::ButtonRow { buttons } => {
            let mut line = div()
                .id(format!("rich-button-row-{row_id}-{index}"))
                .flex()
                .gap_1();
            for (button_index, button) in buttons.iter().enumerate() {
                line = line.child(
                    inline_keyboard_button(
                        chat_id,
                        message_id,
                        index,
                        button_index,
                        button,
                        None,
                        false,
                        cx,
                    )
                    .flex_1(),
                );
            }
            Some(line.into_any_element())
        }
        RichBlock::Divider => Some(
            div()
                .id(format!("rich-divider-{row_id}-{index}"))
                .h_px()
                .w_full()
                .bg(cx.theme().border)
                .into_any_element(),
        ),
        RichBlock::Empty | RichBlock::Unsupported { .. } => None,
    }
}

/// The box a link preview picture takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum ThumbFrame {
    /// A fixed box: the article thumbnail, an album strip tile.
    Fixed(Pixels, Pixels),
    /// The large photo: the card's whole inside, at least `min_width`,
    /// at `ratio` (width over height).
    Fill { min_width: Pixels, ratio: f32 },
}

impl ThumbFrame {
    /// The widest box the picture is drawn in, to decode it for.
    fn decode_box(self) -> (Pixels, Pixels) {
        match self {
            Self::Fixed(w, h) => (w, h),
            Self::Fill { min_width, ratio } => {
                // Decoded for the widest card, so a wider history never
                // shows it upscaled.
                let widest =
                    min_width.max(px(crate::ui::history::bubble_width::preview_inner_max(
                        crate::ui::history::bubble_width::BubbleRoom::wide(false),
                    ) as f32));
                (widest, widest / ratio.max(0.01))
            }
        }
    }

    fn apply<E: Styled>(self, element: E) -> E {
        match self {
            Self::Fixed(w, h) => element.w(w).h(h).flex_shrink_0(),
            Self::Fill { min_width, ratio } => {
                element.w_full().min_w(min_width).aspect_ratio(ratio)
            }
        }
    }
}

pub(in crate::ui) fn preview_thumb(
    row_id: u64,
    photo: &oxi::telegram::envelope::PhotoContent,
    frame: ThumbFrame,
    files: &oxi::state::FileMap,
    downloading: &oxi::state::DownloadIntents,
    media_roots: &[PathBuf],
) -> AnyElement {
    if let Some(path) = photo_display_path(photo, files, media_roots) {
        let small = photo
            .thumb_size()
            .and_then(|size| files.get(&size.file_id.0)?.usable_path())
            .and_then(|small| sandboxed_display_path(small, media_roots))
            .filter(|small| *small != path);
        let dims = photo
            .largest_size()
            .or_else(|| photo.thumb_size())
            .map(|size| (size.width, size.height));
        let (area, cover) = (frame.decode_box(), super::super::image_budget::Fit::Cover);
        // The small size stays until the full one that landed is decoded.
        let source = match small {
            Some(small) => {
                super::super::image_budget::sized_media_over(&path, &small, area, dims, cover)
            }
            None => super::super::image_budget::sized_media(&path, area, dims, cover),
        };
        // The box decides the size; the picture covers it. (An `img`
        // sized by width alone would take its file's proportions.)
        let picture = img(source)
            .id(("link-preview-img", row_id))
            .debug_selector(move || format!("link-preview-photo-{row_id}"))
            .absolute()
            .inset_0()
            .size_full()
            .rounded_md()
            .object_fit(ObjectFit::Cover)
            .with_fallback(|| {
                div()
                    .size_full()
                    .rounded_md()
                    .bg(fill_muted())
                    .into_any_element()
            });
        return frame
            .apply(div().relative())
            .rounded_md()
            .child(picture)
            .into_any_element();
    }
    let file_id = photo
        .thumb_size()
        .map(|size| size.file_id)
        .unwrap_or(FileId(0));
    let label = if file_is_downloading(file_id, files, downloading) {
        "…"
    } else {
        tr(keys::Q_MISC_PREVIEW)
    };
    frame
        .apply(div().id(("link-preview-ph", row_id)))
        .rounded_md()
        .bg(fill_muted())
        .flex()
        .items_center()
        .justify_center()
        .child(div().text_xs().text_color(text_bright()).child(label))
        .into_any_element()
}

/// Full local timestamp (`28 September 2026, 21:42`).
pub(in crate::ui) fn format_unix_date_time(unix: i64) -> String {
    oxi::local_time::full_stamp(&oxi::local_time::civil_local(unix))
}

#[allow(dead_code)]
pub(in crate::ui) fn reply_quote_strip(
    row_id: MessageId,
    target_id: MessageId,
    preview: String,
    cx: &mut Context<OxiApp>,
) -> AnyElement {
    div()
        .id(("reply-quote", row_id.0 as u64))
        .role(Role::Button)
        .aria_label(tr_with(
            keys::Q_MISC_GO_TO_REPLIED_MESSAGE,
            &[("preview", &preview.to_string())],
        ))
        .tab_index(0)
        .mt_1()
        .mb_1()
        .px_2()
        .py_1()
        .rounded_md()
        .border_l_2()
        .border_color(accent())
        .bg(bg_canvas())
        .cursor_pointer()
        .pressable(cx.theme())
        .on_click(cx.listener(move |this, _, _, cx| {
            this.jump_to_replied_message(target_id, cx);
        }))
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(accent())
                .child(tr(keys::Q_MISC_REPLY)),
        )
        .child(div().text_xs().truncate().text_color(text_primary()).child(
            super::super::bidi_line::one_line_plain(super::super::search_ui::one_line_preview(
                &preview,
            )),
        ))
        .into_any_element()
}

#[cfg(test)]
mod reveal_tests {
    use super::super::{InlineAction, RichPart, paragraph_text};
    use oxi::text::{TextEntity, TextEntityKind, TextRun, styled_runs};
    use std::collections::HashMap;

    #[test]
    fn rich_folds_honor_each_default_and_toggle_independently() {
        let mut folds = super::RichFolds::default();
        let a = (oxi::ids::MessageId(1), 0);
        let b = (oxi::ids::MessageId(1), 2);
        assert!(!folds.is_open(a, false));
        assert!(folds.is_open(b, true));
        folds.toggle(a);
        assert!(folds.is_open(a, false));
        assert!(folds.is_open(b, true));
        folds.toggle(b);
        assert!(!folds.is_open(b, true));
        folds.toggle(a);
        assert!(!folds.is_open(a, false));
    }

    fn spoiler() -> Vec<TextRun> {
        styled_runs(
            "x",
            &[TextEntity {
                utf8_start: 0,
                utf8_end: 1,
                kind: TextEntityKind::Spoiler,
            }],
        )
    }

    fn reveal_key(part: RichPart) -> Option<(i64, u64, u64, bool)> {
        let revealed = crate::ui::message_text::revealed::Revealed::default();
        let empty = HashMap::new();
        let layered = HashMap::new();
        let text = paragraph_text(
            &spoiler(),
            part.first_run(),
            (1, 2),
            false,
            &revealed,
            &empty,
            &layered,
        );
        text.targets.iter().find_map(|target| match &target.action {
            InlineAction::RevealSpoiler(key) => Some(*key),
            _ => None,
        })
    }

    #[test]
    fn a_spoiler_at_the_same_run_of_another_text_keeps_its_own_key() {
        let pieces = std::cell::Cell::new(0);
        let item = |block, part| {
            reveal_key(RichPart {
                pieces: &pieces,
                block,
                part,
            })
        };
        assert!(item(0, 0).is_some());
        assert_ne!(item(0, 0), item(1, 0), "two blocks");
        assert_ne!(item(0, 0), item(0, 1), "two list items");
        assert_ne!(item(1, 0), item(0, 1), "across blocks and items");
    }

    #[test]
    fn revealing_one_text_leaves_the_other_hidden() {
        let pieces = std::cell::Cell::new(0);
        let block = |block| RichPart {
            pieces: &pieces,
            block,
            part: 0,
        };
        let (first, second) = (block(0), block(1));
        let Some(key) = reveal_key(first) else {
            panic!("the run is a spoiler");
        };
        let mut revealed = crate::ui::message_text::revealed::Revealed::default();
        revealed.reveal_spoiler(key);
        let (empty, layered) = (HashMap::new(), HashMap::new());
        let hidden = |part: RichPart<'_>| {
            !paragraph_text(
                &spoiler(),
                part.first_run(),
                (1, 2),
                false,
                &revealed,
                &empty,
                &layered,
            )
            .targets
            .is_empty()
        };
        assert!(!hidden(first));
        assert!(hidden(second));
    }
}
