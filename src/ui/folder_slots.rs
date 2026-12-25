//! The folder tabs' slots: which tabs there are, in what order, and which
//! one is selected. `folder_tabs` draws them, as a strip or as a column.
#![deny(clippy::indexing_slicing)]

use super::app::{ChatCategory, ChatListFilter};
use super::folder_glyphs::folder_glyph;
use gpui_kit::assets::IconName;
use quill::lang::{keys, tr};
use quill::state::FolderBadge;

/// What a slot selects. The order of the slots is the order of the tabs:
/// the folders with All at its position among them (Premium can move it).
/// The Unread and Archived category filters are no folders of yours: they
/// open from the All tab's menu and the main menu, and have a tab, last,
/// only while they show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum FolderSlotKind {
    All,
    Newsfeed,
    Folder(i32),
    /// A bot account's built-in folder.
    Category(ChatCategory),
    Unread,
    Archived,
}

pub(in crate::ui) struct FolderSlot {
    pub kind: FolderSlotKind,
    pub name: String,
    pub glyph: IconName,
    /// Unread chats in this folder (tdesktop `setUnreadCount`).
    pub badge: Option<FolderBadge>,
}

/// The slots for a folder list `(id, name, icon name)` with All at
/// `main_position` among the folders (clamped to the end), and the category
/// `filter` on screen.
pub(in crate::ui) fn build_slots(
    folders: &[(i32, String, String)],
    main_position: usize,
    filter: ChatListFilter,
) -> Vec<FolderSlot> {
    let mut slots: Vec<FolderSlot> = folders
        .iter()
        .map(|(id, name, icon)| FolderSlot {
            kind: FolderSlotKind::Folder(*id),
            name: name.clone(),
            glyph: folder_glyph(icon),
            badge: None,
        })
        .collect();
    slots.insert(
        main_position.min(slots.len()),
        FolderSlot {
            kind: FolderSlotKind::All,
            name: tr(keys::FILTERS_ALL_SHORT).into(),
            glyph: folder_glyph(tr(keys::FILTERS_ALL_SHORT)),
            badge: None,
        },
    );
    match filter {
        ChatListFilter::Unread => slots.push(FolderSlot {
            kind: FolderSlotKind::Unread,
            name: tr(keys::FILTERS_NAME_UNREAD).into(),
            glyph: folder_glyph(tr(keys::FILTERS_NAME_UNREAD)),
            badge: None,
        }),
        ChatListFilter::Archived => slots.push(FolderSlot {
            kind: FolderSlotKind::Archived,
            name: tr(keys::FILTERS_TYPE_NO_ARCHIVED).into(),
            glyph: IconName::Archive,
            badge: None,
        }),
        _ => {}
    }
    slots
}

/// The PM, Groups and Channels slots of a bot account.
pub(in crate::ui) fn category_slots() -> [FolderSlot; 3] {
    ChatCategory::ALL.map(|category| {
        let (name, glyph) = match category {
            ChatCategory::Private => ("PM".to_string(), IconName::User),
            ChatCategory::Groups => (tr(keys::FILTERS_TYPE_GROUPS).to_string(), IconName::Users),
            ChatCategory::Channels => (
                tr(keys::FILTERS_TYPE_CHANNELS).to_string(),
                IconName::Megaphone,
            ),
        };
        FolderSlot {
            kind: FolderSlotKind::Category(category),
            name,
            glyph,
            badge: None,
        }
    })
}

/// Which slot is selected for the current filter and folder tab.
pub(in crate::ui) fn selected_slot(
    slots: &[FolderSlot],
    filter: ChatListFilter,
    folder_tab: Option<i32>,
) -> usize {
    let wanted = match (filter, folder_tab) {
        (ChatListFilter::Unread, _) => FolderSlotKind::Unread,
        (ChatListFilter::Archived, _) => FolderSlotKind::Archived,
        (ChatListFilter::Category(category), _) => FolderSlotKind::Category(category),
        (_, Some(id)) => FolderSlotKind::Folder(id),
        _ => FolderSlotKind::All,
    };
    slots.iter().position(|s| s.kind == wanted).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{FolderSlotKind, build_slots, selected_slot};
    use crate::ui::app::ChatListFilter;

    fn folders() -> Vec<(i32, String, String)> {
        vec![
            (4, "Work".into(), "Work".into()),
            (9, "News".into(), "Channels".into()),
        ]
    }

    #[test]
    fn slots_are_all_and_the_folders() {
        let slots = build_slots(&folders(), 0, ChatListFilter::All);
        let kinds: Vec<_> = slots.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            vec![
                FolderSlotKind::All,
                FolderSlotKind::Folder(4),
                FolderSlotKind::Folder(9),
            ]
        );
        assert_eq!(slots[1].name, "Work");
    }

    #[test]
    fn a_category_filter_has_a_slot_only_while_it_shows() {
        for (filter, kind) in [
            (ChatListFilter::Unread, FolderSlotKind::Unread),
            (ChatListFilter::Archived, FolderSlotKind::Archived),
        ] {
            let slots = build_slots(&folders(), 0, filter);
            assert_eq!(slots.len(), 4);
            assert_eq!(slots.last().map(|s| s.kind), Some(kind));
        }
    }

    #[test]
    fn selection_follows_filter_then_folder() {
        let selected =
            |filter, folder| selected_slot(&build_slots(&folders(), 0, filter), filter, folder);
        assert_eq!(selected(ChatListFilter::All, None), 0);
        assert_eq!(selected(ChatListFilter::All, Some(9)), 2);
        assert_eq!(selected(ChatListFilter::Unread, Some(9)), 3);
        assert_eq!(selected(ChatListFilter::Archived, None), 3);
        // A folder that vanished falls back to All.
        assert_eq!(selected(ChatListFilter::All, Some(77)), 0);
    }

    #[test]
    fn all_sits_at_the_main_list_position() {
        let kinds = |position| -> Vec<_> {
            build_slots(&folders(), position, ChatListFilter::All)
                .iter()
                .map(|s| s.kind)
                .collect()
        };
        assert_eq!(
            kinds(1),
            vec![
                FolderSlotKind::Folder(4),
                FolderSlotKind::All,
                FolderSlotKind::Folder(9),
            ]
        );
        assert_eq!(kinds(9).get(2), Some(&FolderSlotKind::All));
        let slots = build_slots(&folders(), 2, ChatListFilter::All);
        assert_eq!(selected_slot(&slots, ChatListFilter::All, None), 2);
    }
}
