//! The ID row of a profile (AyuGram `showPeerId`): the peer's id over "ID";
//! a click copies it.
#![deny(clippy::indexing_slicing)]

use super::*;

pub(super) fn copy_action(id: String) -> CopyAction {
    CopyAction {
        text: id,
        menu: tr(keys::Q_OXI_COPY_PEER_ID),
        toast: tr(keys::Q_OXI_PEER_ID_COPIED),
    }
}

impl QuillApp {
    /// The ID of a group's or channel's profile, in a card of its own like
    /// the link's; `None` while ids are hidden.
    pub(in crate::ui) fn chat_id_card(
        &self,
        chat_id: ChatId,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let kind = &self.session()?.chats.get(&chat_id.0)?.kind;
        let id = quill::oxi::options::peer_id_text(chat_id, kind)?;
        let label = tr(keys::Q_OXI_PEER_ID);
        let hover = cx.theme().secondary;
        let owner = cx.entity().downgrade();
        let copy = copy_action(id.clone());
        let tapped = copy.clone();
        Some(
            div()
                .id("group-peer-id")
                .debug_selector(|| "group-peer-id".into())
                .flex()
                .flex_col()
                .w_full()
                .px_3()
                .py_2()
                .rounded_lg()
                .border_1()
                .border_color(cx.theme().border)
                .cursor_pointer()
                .role(gpui_kit::Role::Button)
                .aria_label(format!("{label}: {id}"))
                .tab_index(0)
                .hover(move |style| style.bg(hover))
                .child(div().text_sm().child(id))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.copy_profile_text(&tapped.text, tapped.toast, cx);
                }))
                .context_menu(move |menu, _, _| copy_menu(menu, &owner, std::iter::once(&copy)))
                .occlude(true)
                .into_any_element(),
        )
    }
}
