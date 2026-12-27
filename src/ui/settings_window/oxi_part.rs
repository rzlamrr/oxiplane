//! The parts of the Oxi page. It has too many settings to show at once, so
//! one part shows at a time, chosen above it; a search result opens the part
//! its row is in.
#![deny(clippy::indexing_slicing)]

use super::{Arrival, OxiApp};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::*;
use oxi::lang::{Key, keys, tr};
use oxi::settings_catalog::{self, Page};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::ui) enum OxiPart {
    /// What others can see: ghost and streamer mode, and the questions
    /// before sending.
    #[default]
    Privacy,
    /// Kept messages, message tools, the message menu and filters.
    Messages,
    /// What chats and the chat list show.
    Chats,
    /// Shapes, marks, and which buttons there are.
    Look,
}

impl OxiPart {
    const ALL: [Self; 4] = [Self::Privacy, Self::Messages, Self::Chats, Self::Look];

    fn title(self) -> Key {
        match self {
            Self::Privacy => keys::Q_MEDIA_PRIVACY,
            Self::Messages => keys::Q_CHAT_MESSAGES,
            Self::Chats => keys::RECENT_CHATS,
            Self::Look => keys::Q_MISC_APPEARANCE,
        }
    }

    /// The titles of the groups in this part, as the catalog names them.
    fn sections(self) -> &'static [Key] {
        match self {
            Self::Privacy => &[
                keys::Q_OXI_SEC_GHOST,
                keys::Q_OXI_SEC_STREAMER,
                keys::Q_OXI_SEC_ASK,
            ],
            Self::Messages => &[
                keys::Q_OXI_SEC_KEPT,
                keys::Q_OXI_TOOLS_SEC,
                keys::Q_OXI_LOOK_SEC_MESSAGE_MENU,
                keys::Q_OXI_SEC_FILTERS,
            ],
            Self::Chats => &[
                keys::NOTIFICATION_REACTIONS,
                keys::Q_MISC_STICKERS,
                keys::Q_OXI_DISPLAY_SEC_CHATS,
                keys::Q_OXI_DISPLAY_SEC_LIST,
                keys::Q_OXI_SEC_SHOW,
            ],
            Self::Look => &[],
        }
    }

    /// The part with the row of the catalog entry `id`; `None` for a row of
    /// another page. A group that names no part of its own is in Look.
    fn of(id: &str) -> Option<Self> {
        let entry =
            settings_catalog::all().find(|entry| entry.page == Page::Oxi && entry.id == id)?;
        let part = entry.section.and_then(|section| {
            Self::ALL
                .into_iter()
                .find(|part| part.sections().contains(&section))
        });
        Some(part.unwrap_or(Self::Look))
    }
}

impl OxiApp {
    /// The page on screen scrolls to the row `target` (a catalog id) and
    /// washes it.
    pub(super) fn land_on_setting(&mut self, target: &'static str, cx: &mut Context<Self>) {
        if let Some(part) = OxiPart::of(target) {
            self.settings.oxi_part = part;
        }
        self.settings.arrival = Some(Arrival::new(target, cx.background_executor().now()));
    }

    pub(super) fn oxi_part_tabs(&self, cx: &mut Context<Self>) -> TabBar {
        let shown = self.settings.oxi_part;
        TabBar::new("oxi-parts")
            .segmented()
            .w_full()
            .selected_index(
                OxiPart::ALL
                    .iter()
                    .position(|&part| part == shown)
                    .unwrap_or(0),
            )
            .children(OxiPart::ALL.map(|part| Tab::new().flex_1().label(tr(part.title()))))
            .on_click(cx.listener(|this, at: &usize, _, cx| {
                if let Some(&part) = OxiPart::ALL.get(*at) {
                    this.settings.oxi_part = part;
                    this.settings.arrival = None;
                    cx.notify();
                }
            }))
    }
}
