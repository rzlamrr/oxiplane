//! The onboarding's last card: pick a layout (Classic or Floating) over the
//! signed-in app, which changes with the pick. The tiles are the ones
//! Settings › Appearance shows, so a pick here is the pref the Settings card
//! writes (docs/decisions/floating-layout.md).
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::theme::ActiveTheme;
use gpui_kit::*;
use oxi::lang::{keys, tr};

/// The layout card's width: its two tiles side by side. It stays small, so
/// the app behind it shows.
const STYLE_CARD_WIDTH: f32 = 480.;

impl OxiApp {
    /// The layout card: heading, the picker, where to change it later, and
    /// the button that finishes onboarding.
    pub(super) fn first_run_style(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        super::first_run_ui::card()
            .w(px(STYLE_CARD_WIDTH))
            .p_5()
            .gap_4()
            .child(super::first_run_ui::heading(tr(
                keys::Q_FIRST_RUN_STYLE_TITLE,
            )))
            .child(self.layout_picker(cx))
            .children(self.layout_wallpaper_offer(cx))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(muted)
                            .child(tr(keys::Q_FIRST_RUN_STYLE_LATER)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .debug_selector(|| "first-run-start".into())
                            .child(
                                Button::new("first-run-start")
                                    .label(tr(keys::START_MSGS))
                                    .primary()
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.next_first_run_card(cx)),
                                    ),
                            ),
                    ),
            )
    }
}
