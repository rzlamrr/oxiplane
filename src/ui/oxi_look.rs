//! The look options of `oxi::oxi::look` as the interface draws them:
//! avatar and bubble corners, the font of code, the marks in a message's
//! footer, and which buttons show.
//!
//! Avatars and text are drawn by free functions with no app at hand, as the
//! palette is (`chat_theme`), so what they need is kept for the UI thread
//! ([`apply`]); each test thread has its own. The rows in Settings are in
//! `settings_window/oxi_look.rs`.
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use super::synthetic::JOINED_RADIUS;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::InputState;
use gpui_kit::component::slider::SliderState;
use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use oxi::lang::{keys, tr};
use oxi::oxi::look::{AVATAR_CORNERS_MAX, ComposerButton, LookOptions, MarkStyle};
use std::cell::Cell;

/// Monospace family for code while none is chosen. macOS has no generic
/// `monospace` alias, so name its system face; elsewhere the generic family
/// resolves through the platform font stack.
#[cfg(target_os = "macos")]
const DEFAULT_MONO_FONT: &str = "Menlo";
#[cfg(target_os = "windows")]
const DEFAULT_MONO_FONT: &str = "Consolas";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const DEFAULT_MONO_FONT: &str = "monospace";

/// The shape settings, small enough to copy for every avatar and bubble.
#[derive(Clone, Copy)]
struct Shape {
    bubble_radius: Option<u8>,
    remove_bubble_tail: bool,
    avatar_corners: u8,
    same_forum_corners: bool,
    mark_style: MarkStyle,
}

/// The strings: the chosen monospace family and the marks, `None` for the
/// defaults.
#[derive(Clone, Default)]
struct Texts {
    mono_font: Option<SharedString>,
    edited_mark: Option<SharedString>,
    deleted_mark: Option<SharedString>,
}

thread_local! {
    static SHAPE: Cell<Shape> = const {
        Cell::new(Shape {
            bubble_radius: None,
            remove_bubble_tail: false,
            avatar_corners: AVATAR_CORNERS_MAX,
            same_forum_corners: false,
            mark_style: MarkStyle::Text,
        })
    };
    static TEXTS: Cell<Texts> = const {
        Cell::new(Texts { mono_font: None, edited_mark: None, deleted_mark: None })
    };
}

fn texts() -> Texts {
    TEXTS.with(|cell| {
        let texts = cell.take();
        cell.set(texts.clone());
        texts
    })
}

/// Draw with the options of now from here on. `apply_appearance` calls it,
/// so it runs once the fonts are known and before the first row draws.
pub(in crate::ui) fn apply(cx: &App) {
    let options = oxi::oxi::look::current();
    SHAPE.set(Shape {
        bubble_radius: options.bubble_radius,
        remove_bubble_tail: options.remove_bubble_tail,
        avatar_corners: options.avatar_corners,
        same_forum_corners: options.same_forum_corners,
        mark_style: options.mark_style,
    });
    let own = |mark: &str| (!mark.is_empty()).then(|| SharedString::from(mark.to_string()));
    TEXTS.set(Texts {
        // A font that is no longer installed gives way to the default.
        mono_font: super::appearance_power::installed_family(&options.mono_font, cx),
        edited_mark: own(&options.edited_mark),
        deleted_mark: own(&options.deleted_mark),
    });
}

/// The family code is drawn in.
pub(in crate::ui) fn mono_font() -> SharedString {
    texts().mono_font.unwrap_or(DEFAULT_MONO_FONT.into())
}

/// The corner radius of an avatar `size` wide.
pub(in crate::ui) fn avatar_radius(size: Pixels) -> Pixels {
    px(oxi::oxi::look::avatar_radius(
        SHAPE.get().avatar_corners,
        size.into(),
    ))
}

/// Whether the picture of a group with topics is shaped as every other one.
pub(in crate::ui) fn same_forum_corners() -> bool {
    SHAPE.get().same_forum_corners
}

/// The radius of a message bubble's free corners.
pub(in crate::ui) fn bubble_radius(cx: &App) -> Pixels {
    SHAPE
        .get()
        .bubble_radius
        .map_or_else(|| cx.theme().radius_2xl(), |radius| px(f32::from(radius)))
}

/// A bubble's four corners. On the side facing the sender's avatar the
/// bottom corner is small (the tail of a run's last bubble, the join of the
/// others) and so is the top corner when the bubble continues the one above.
pub(in crate::ui) fn bubble_corners(
    right: bool,
    joined_above: bool,
    ends_run: bool,
    large: Pixels,
) -> Corners<Pixels> {
    let small = px(JOINED_RADIUS).min(large);
    let top = if joined_above { small } else { large };
    let bottom = if small_bottom(ends_run) { small } else { large };
    if right {
        Corners {
            top_left: large,
            top_right: top,
            bottom_right: bottom,
            bottom_left: large,
        }
    } else {
        Corners {
            top_left: top,
            top_right: large,
            bottom_right: large,
            bottom_left: bottom,
        }
    }
}

/// Whether the bottom corner at the sender's side is small: always, but for
/// a run's last bubble once the tails are removed.
pub(in crate::ui) fn small_bottom(ends_run: bool) -> bool {
    !(ends_run && SHAPE.get().remove_bubble_tail)
}

/// What a message's footer can mark.
#[derive(Clone, Copy)]
pub(in crate::ui) enum Mark {
    Edited,
    /// Deleted on Telegram, kept on this device.
    Deleted,
}

impl Mark {
    fn words(self) -> &'static str {
        tr(match self {
            Self::Edited => keys::Q_MEDIA_EDITED,
            Self::Deleted => keys::Q_OXI_DELETED,
        })
    }

    /// The user's own text for it.
    fn own_text(self) -> Option<SharedString> {
        match self {
            Self::Edited => texts().edited_mark,
            Self::Deleted => texts().deleted_mark,
        }
    }
}

/// The mark as the footer shows it. It is announced in words either way.
pub(in crate::ui) fn mark(mark: Mark) -> AnyElement {
    let shown = match SHAPE.get().mark_style {
        MarkStyle::Icon => Icon::new(match mark {
            Mark::Edited => IconName::Pencil,
            Mark::Deleted => IconName::Trash,
        })
        .size(px(12.))
        .into_any_element(),
        MarkStyle::Text => mark
            .own_text()
            .unwrap_or_else(|| mark.words().into())
            .into_any_element(),
    };
    div()
        .id("message-mark")
        .role(Role::Label)
        .aria_label(mark.words())
        .child(shown)
        .into_any_element()
}

/// Room the default mark takes in the footer, the gap after it included.
const DEFAULT_MARK_WIDTH: f32 = 44.;
/// The icon and the gap after it.
const ICON_MARK_WIDTH: f32 = 20.;
/// The gap between two parts of the footer (`gap_2`).
const MARK_GAP: f32 = 8.;

/// The most a character takes at the footer's 12px, by the widest interface
/// fonts: more than an em for emoji and CJK.
fn letter_width(c: char) -> f32 {
    match c {
        'W' | 'M' | 'm' | 'w' | '@' | '%' => 12.,
        'a'..='z' | '0'..='9' | ' ' => 8.,
        c if c.is_ascii() => 10.5,
        _ => 15.,
    }
}

/// Room the mark takes in a footer. The user's own text is reckoned by its
/// characters, so the time does not run over the message.
pub(in crate::ui) fn mark_width(mark: Mark) -> Pixels {
    px(match (SHAPE.get().mark_style, mark.own_text()) {
        (MarkStyle::Icon, _) => ICON_MARK_WIDTH,
        (MarkStyle::Text, None) => DEFAULT_MARK_WIDTH,
        (MarkStyle::Text, Some(text)) => MARK_GAP + text.chars().map(letter_width).sum::<f32>(),
    })
}

/// The controls of Settings → Oxi that hold state: the font list, the
/// fields of the marks and the sliders with the value each shows.
pub(in crate::ui) struct LookControls {
    pub(in crate::ui) mono_font: super::appearance_power::FontPicker,
    pub(in crate::ui) edited_mark: Entity<InputState>,
    pub(in crate::ui) deleted_mark: Entity<InputState>,
    pub(in crate::ui) bubble_radius: (u8, Entity<SliderState>),
    pub(in crate::ui) avatar_corners: (u8, Entity<SliderState>),
}

impl OxiApp {
    /// The single funnel for the look options: change, persist, redraw every
    /// window. Text that takes other room lays the open chats out again.
    pub(in crate::ui) fn set_look(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut LookOptions),
    ) {
        let before = oxi::oxi::look::current();
        let mut options = LookOptions::clone(&before);
        change(&mut options);
        options.sanitize();
        if options == *before {
            return;
        }
        oxi::oxi::look::save(&Self::appearance_paths(), &options);
        let same_sizes = options.same_text_sizes(&before);
        oxi::oxi::look::set(options);
        // The tray's menu has rows of its own to show or hide.
        oxi::wake::CHROME.poke();
        apply(cx);
        if same_sizes {
            cx.refresh_windows();
        } else {
            // The controls sit in Settings, which the main window draws, and
            // their events can arrive while another window's state is in place.
            self.in_window_scope(None, cx, |app, cx| app.appearance_layout_changed(cx));
        }
        cx.notify();
    }

    /// Whether the message box shows `button`.
    pub(in crate::ui) fn shows_composer_button(&self, button: ComposerButton) -> bool {
        oxi::oxi::look::current().shows_button(button)
    }

    /// The message box's button for emoji, stickers and GIFs.
    pub(in crate::ui) fn composer_emoji_button(&self, cx: &mut Context<Self>) -> Button {
        Button::new("composer-emoji")
            .icon(IconName::FaceSlightlySmiling)
            .ghost()
            .map(|button| self.composer_cell().button(button))
            .tooltip(if self.sticker_panel_open() {
                tr(keys::Q_CHAT_CLOSE_STICKERS)
            } else {
                tr(keys::Q_CHAT_STICKERS)
            })
            .accessibility_label(tr(keys::Q_CHAT_STICKERS))
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_media_panel(super::media_panel::PanelTab::Emoji, cx);
            }))
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "oxi_look_tests.rs"]
mod tests;
