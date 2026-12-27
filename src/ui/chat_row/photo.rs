//! A chat's photo in the lists: round, and a rounded square for a group
//! with topics (tdesktop `ForumUserpicRadiusMultiplier`), which so needs no
//! label of its own. A look option gives it the shape of the others.

use super::*;

/// The photo's outline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum PhotoShape {
    #[default]
    Chat,
    /// A group with topics.
    Forum,
}

impl PhotoShape {
    /// A forum photo's corner radius, as a share of its width.
    const FORUM_CORNERS: f32 = 0.3;

    pub(in crate::ui) fn of(chat: &ChatSummary) -> Self {
        if chat.is_forum_chat() {
            Self::Forum
        } else {
            Self::Chat
        }
    }

    /// The corner radius of a photo `size` wide. The corners picked in
    /// Settings are the most a forum's take, and exactly what they take with
    /// the option for it on.
    pub(in crate::ui) fn radius(self, size: f32) -> Pixels {
        let picked = crate::ui::oxi_look::avatar_radius(px(size));
        match self {
            Self::Chat => picked,
            Self::Forum if crate::ui::oxi_look::same_forum_corners() => picked,
            Self::Forum => picked.min(px(size * Self::FORUM_CORNERS)),
        }
    }
}

impl OxiApp {
    /// The outline of `chat_id`'s photo.
    pub(in crate::ui) fn chat_photo_shape(&self, chat_id: ChatId) -> PhotoShape {
        self.session()
            .and_then(|s| s.chats.get(&chat_id.0))
            .map_or_else(PhotoShape::default, PhotoShape::of)
    }
}

/// Phase 6: circular initials avatar (contact rows, info panels) shown
/// when no downloaded profile photo is available.
/// kit Phase 4: kit `Avatar` — initials + theme fallback colors.
pub(in crate::ui) fn initials_avatar(name: &str, size: f32) -> impl IntoElement {
    kit_avatar_element(name, None, px(size))
}

/// Parity slice: circular chat avatar — the downloaded `chat.photo.small`
/// thumbnail when available, otherwise the kit's initials + theme
/// fallback colors. Used by chat-list rows, the conversation header, and
/// info panels.
/// kit Phase 4: kit `Avatar`; the old `chat_avatar_color` palette is gone.
pub(in crate::ui) fn chat_avatar(
    name: &str,
    photo_path: Option<&std::path::Path>,
    size: f32,
) -> impl IntoElement {
    kit_avatar_element(name, photo_path, px(size))
}

/// [`chat_avatar`] in the chat's own shape.
pub(in crate::ui) fn shaped_chat_avatar(
    name: &str,
    photo_path: Option<&std::path::Path>,
    size: f32,
    shape: PhotoShape,
) -> AnyElement {
    kit_avatar_rounded(name, photo_path, px(size), shape.radius(size))
}

/// Saved Messages' avatar: a bookmark on the accent color (Telegram
/// Desktop draws it instead of your own photo).
pub(in crate::ui) fn saved_messages_avatar(size: f32) -> AnyElement {
    div()
        .size(px(size))
        .flex_none()
        .rounded(crate::ui::oxi_look::avatar_radius(px(size)))
        .bg(accent())
        .flex()
        .items_center()
        .justify_center()
        .child(
            Icon::new(IconName::Bookmark)
                .size(px(size * 0.45))
                .text_color(gpui_kit::white()),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::PhotoShape;
    use gpui_kit::px;

    #[test]
    fn a_group_with_topics_has_a_rounded_square_photo() {
        assert_eq!(PhotoShape::Chat.radius(46.), px(23.));
        assert!(PhotoShape::Forum.radius(46.) < px(15.));
    }
}
