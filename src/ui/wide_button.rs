//! How much room an icon button takes the pointer in. The icon keeps its
//! size; the button around it fills what is free up to the next thing that
//! can be clicked, so nobody has to aim at the glyph.
//!
//! Two neighbours must never overlap: GPUI gives a click to every plain
//! element under the pointer, not only to the top one. A bar's buttons
//! therefore stand side by side with no gap ([`WideButton::bar_cell`]), and
//! a lone button grows by at most half the gap to the next one
//! ([`WideButton::reach`]).
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use crate::ui::chrome::bars::{bar_button, beside_line};
use gpui_kit::component::button::Button;
use gpui_kit::*;
use oxi::style::{BarButton, Corner};

/// The message box's side padding.
pub(super) const COMPOSER_INSET_X: f32 = 12.;
/// A button in the conversation header.
pub(super) const HEADER_CELL: f32 = 44.;

pub(super) trait WideButton: Styled + Sized {
    /// One cell of a bar: `width` across and as tall as the bar, which lays
    /// its buttons out in a row that stretches them.
    fn bar_cell(self, width: f32) -> Self {
        self.flex_none().w(px(width)).h_auto().self_stretch()
    }

    /// A button with an edge of `base` that takes the pointer `x` further to
    /// each side and `y` further up and down, and moves nothing.
    fn reach(self, base: f32, x: f32, y: f32) -> Self {
        self.w(px(base + 2. * x))
            .h(px(base + 2. * y))
            .mx(px(-x))
            .my(px(-y))
    }

    /// A button with an edge of `base` that takes `[top, right, bottom,
    /// left]` more, clockwise from the top. The icon stays where it was.
    fn room(self, base: f32, sides: [f32; 4]) -> Self {
        self.fill_room(base, sides).take_room(sides)
    }

    /// The first half of [`WideButton::room`]: the size. For a menu's
    /// button, whose box takes [`room_slot`].
    fn fill_room(self, base: f32, [top, right, bottom, left]: [f32; 4]) -> Self {
        self.w(px(base + left + right))
            .h(px(base + top + bottom))
            .pt(px(top))
            .pr(px(right))
            .pb(px(bottom))
            .pl(px(left))
    }

    /// The second half: reaching past the element's place in the layout.
    fn take_room(self, [top, right, bottom, left]: [f32; 4]) -> Self {
        self.mt(px(-top))
            .mr(px(-right))
            .mb(px(-bottom))
            .ml(px(-left))
    }
}

impl<E: Styled> WideButton for E {}

/// A style file's size for a bar's button. Without one the button keeps the
/// room it was given.
pub(super) fn styled_button(button: Button, sizes: Option<BarButton>) -> Button {
    match sizes {
        Some(sizes) => bar_button(button, sizes),
        None => button,
    }
}

/// The style of the box a menu's button sits in, so that a
/// [`WideButton::bar_cell`] fills the bar through it.
pub(super) fn bar_cell_slot() -> StyleRefinement {
    StyleRefinement::default().flex().flex_none().self_stretch()
}

/// The style of the box a menu's button sits in, around a
/// [`WideButton::fill_room`]. The box opens the menu, so it is as large.
pub(super) fn room_slot(sides: [f32; 4]) -> StyleRefinement {
    StyleRefinement::default().flex_none().take_room(sides)
}

/// A button's room in the message box's row.
#[derive(Clone, Copy)]
pub(super) struct ComposerCell {
    edge: f32,
    /// Room before and after the button.
    lead: f32,
    trail: f32,
    /// Room to the box's own edge, for the row's first and last button.
    end: f32,
    up: f32,
    down: f32,
    /// The button of a style file, which has its own size and no more room.
    styled: Option<BarButton>,
}

impl ComposerCell {
    pub(super) fn width(self) -> f32 {
        self.edge + self.lead + self.trail
    }

    /// The row's first button: from the box's edge.
    pub(super) fn first(self) -> Self {
        Self {
            lead: self.end,
            ..self
        }
    }

    /// The row's last button: to the box's edge.
    pub(super) fn last(self) -> Self {
        Self {
            trail: self.end,
            ..self
        }
    }

    /// The cell's size, with the button's content where it was. What holds
    /// it takes [`Self::slot`].
    pub(super) fn fill<E: Styled>(self, button: E) -> E {
        if let Some(sizes) = self.styled {
            let button = button
                .w(px(sizes.press))
                .h(px(sizes.press))
                .mx(px(sizes.beside()))
                .my(px(beside_line(sizes)));
            return match sizes.corner {
                Corner::Auto => button,
                Corner::Round => button.rounded_full(),
                Corner::Pixels(corner) => button.rounded(px(corner)),
            };
        }
        button
            .w(px(self.width()))
            .h(px(self.edge + self.up + self.down))
            .pl(px(self.lead))
            .pr(px(self.trail))
            .pt(px(self.up))
            .pb(px(self.down))
    }

    /// Lets a filled box reach past its place in the row.
    pub(super) fn slot<E: Styled>(self, slot: E) -> E {
        if self.styled.is_some() {
            return slot.flex_none();
        }
        slot.flex_none()
            .ml(px(-self.lead))
            .mr(px(-self.trail))
            .mt(px(-self.up))
            .mb(px(-self.down))
    }

    /// [`Self::fill`] and [`Self::slot`] in one, for a button on its own.
    pub(super) fn button<E: Styled>(self, button: E) -> E {
        self.slot(self.fill(button))
    }

    /// The box around a button that has the style's size itself.
    pub(super) fn around<E: Styled>(self, around: E) -> E {
        match self.styled {
            Some(_) => around.flex_none(),
            None => self.button(around),
        }
    }
}

impl OxiApp {
    /// The bar button's size when a style file is drawn.
    pub(super) fn style_file_button(&self, sizes: BarButton) -> Option<BarButton> {
        self.appearance.style.is_some().then_some(sizes)
    }

    /// The cells of the message box's row: up to the rows above it, down to
    /// the box's edge, and side by side.
    pub(super) fn composer_cell(&self) -> ComposerCell {
        let m = self.shape();
        let corner = crate::ui::chrome::bars::corner_inset(&self.shape());
        ComposerCell {
            edge: 32.,
            lead: m.composer_gap / 2.,
            trail: m.composer_gap / 2.,
            end: COMPOSER_INSET_X - corner,
            up: m.composer_padding().0.min(8.),
            // The rich editor's bar stands under the row.
            down: if self.chat_ui.rich.editor_open() {
                0.
            } else {
                (m.composer_padding().0 - corner).max(0.)
            },
            styled: self.style_file_button(m.composer_button()),
        }
    }

    /// The search field's line, from the column's top edge to what is under
    /// the line: `(above, field, below)`.
    pub(super) fn search_line(&self) -> (f32, f32, f32) {
        let m = self.shape();
        (
            m.sidebar_vertical_padding,
            self.shape().search_height,
            m.sidebar_gap,
        )
    }

    /// The room from the search field's line to the column's edge, which the
    /// line's last button takes. None while other buttons follow the line.
    pub(super) fn search_line_edge(&self, cx: &mut Context<Self>) -> f32 {
        if self.folder_rail_active() || self.header_status_buttons(cx).is_empty() {
            self.shape().sidebar_side_padding
        } else {
            0.
        }
    }
}

#[cfg(test)]
#[path = "wide_button_tests.rs"]
mod tests;
