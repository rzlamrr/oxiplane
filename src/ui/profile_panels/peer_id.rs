//! The ID row of a profile (AyuGram `showPeerId`): the peer's id over "ID";
//! a click copies it. A group's or channel's has the day the user joined it,
//! or it was created, under the id.
#![deny(clippy::indexing_slicing)]

use super::*;
use oxi::oxi::chat_since::ChatSince;
use oxi::premium_hub::gift_value::format_value_date;

pub(super) fn copy_action(id: String) -> CopyAction {
    CopyAction {
        text: id,
        menu: tr(keys::Q_OXI_COPY_PEER_ID),
        toast: tr(keys::Q_OXI_PEER_ID_COPIED),
    }
}

/// A value over its label, as in a person's details.
fn fact(value: String, label: &'static str, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .px_3()
        .py_2()
        .child(div().text_sm().child(value))
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
}

impl OxiApp {
    /// The ID and the date of a group's or channel's profile, in a card of
    /// their own like the link's; `None` with neither to show.
    pub(in crate::ui) fn chat_id_card(
        &self,
        chat_id: ChatId,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        let kind = &session.chats.get(&chat_id.0)?.kind;
        let id = oxi::oxi::options::peer_id_text(chat_id, kind);
        let since = session.chat_since(chat_id).map(|since| match since {
            ChatSince::Joined(date) => (date, tr(keys::Q_OXI_YOU_JOINED)),
            ChatSince::Created(date) => (date, tr(keys::Q_PEOPLE_TOPIC_INFO_CREATED)),
        });
        if id.is_none() && since.is_none() {
            return None;
        }
        let border = cx.theme().border;
        let line = id.is_some();
        let id = id.map(|id| self.chat_id_row(id, cx));
        let since = since.map(|(date, label)| {
            fact(format_value_date(i64::from(date)), label, cx)
                .debug_selector(|| "group-since".into())
                .when(line, |row| row.border_t_1().border_color(border))
        });
        Some(
            div()
                .flex()
                .flex_col()
                .w_full()
                .rounded_lg()
                // The card's corners cut the row's hover.
                .clip_rounded()
                .border_1()
                .border_color(border)
                .children(id)
                .children(since)
                .into_any_element(),
        )
    }

    fn chat_id_row(&self, id: String, cx: &mut Context<Self>) -> AnyElement {
        let label = tr(keys::Q_OXI_PEER_ID);
        let hover = cx.theme().secondary;
        let owner = cx.entity().downgrade();
        let copy = copy_action(id.clone());
        let tapped = copy.clone();
        fact(id.clone(), label, cx)
            .id("group-peer-id")
            .debug_selector(|| "group-peer-id".into())
            .cursor_pointer()
            .role(gpui_kit::Role::Button)
            .aria_label(format!("{label}: {id}"))
            .tab_index(0)
            .hover(move |style| style.bg(hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.copy_profile_text(&tapped.text, tapped.toast, cx);
            }))
            .context_menu(move |menu, _, _| copy_menu(menu, &owner, std::iter::once(&copy)))
            .occlude(true)
            .into_any_element()
    }
}
