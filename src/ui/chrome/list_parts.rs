//! Parts of the chat list in each layout: the search field's shape (the
//! chat list's, the main menu's, Contacts', Settings' and the pickers') and
//! the folder tabs' indicator (docs/decisions/floating-layout.md).

use gpui_kit::component::input::Input;
use gpui_kit::component::tab::TabBar;
use gpui_kit::component::theme::Theme;
use gpui_kit::{Styled, px, transparent_black};
use quill::layout_style::{ChromeMetrics, Look};

/// The height of the search field over a picker (emoji, stickers, GIFs).
pub(in crate::ui) const PICKER_SEARCH: f32 = 36.;

/// Every search field, in either layout: a pill filled a shade off the
/// surface it stands on, with no border until it has the focus.
pub(in crate::ui) fn search_field<E: Styled>(this: E, theme: &Theme) -> E {
    this.rounded_full()
        .border_color(transparent_black())
        .bg(theme.foreground.opacity(0.07))
}

/// [`search_field`] over a one-line [`Input`], whose own `h` only sizes a
/// field of many lines.
pub(in crate::ui) fn search_input(input: Input, height: f32, theme: &Theme) -> Input {
    search_field(Styled::h(input, px(height)), theme)
}

/// The folder tabs' indicator: Classic's underline, or a pill that slides
/// between tabs (the kit's Pill variant), glass when glass effects are on.
pub(in crate::ui) fn folder_tabs(bar: TabBar, metrics: &ChromeMetrics) -> TabBar {
    match folder_tabs_pill(metrics) {
        false => bar.underline(),
        true => bar.pill().glass_selection(),
    }
}

/// A segmented `TabBar`: Classic's rounded rectangle, or a capsule like
/// Floating's folder pills. The kit keeps its selected pill concentric with
/// either.
pub(in crate::ui) fn segmented_tabs(bar: TabBar, metrics: &ChromeMetrics, theme: &Theme) -> TabBar {
    match metrics.look {
        Look::Lines => bar,
        Look::Cards => bar.bar_radius(theme.radius_full()),
    }
}

/// Whether the folder tabs' selection is a pill.
pub(in crate::ui) fn folder_tabs_pill(metrics: &ChromeMetrics) -> bool {
    match metrics.look {
        Look::Lines => false,
        Look::Cards => true,
    }
}
