//! The first-run onboarding, drawn from `OxiApp::first_run`
//! (`ui/first_run_state.rs`): a notice that Oxiplane is experimental, then
//! three highlights, then the layout choice (`ui/first_run_style.rs`), then
//! the sign-in screen. It shows once per install, never to someone who was
//! already signed in (`oxi::settings::first_run_pending`), unless it is
//! replayed from Settings › Advanced, where it shows over the signed-in
//! app. A build made with `OXI_ONBOARDING_EVERY_LAUNCH` set shows it on
//! every launch (for trying it out).
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use super::first_run_state::{CARD_IN, FirstRun};
use super::motion::{ease_out_circ, elapsed_since, progress};
use crate::ui::scroll_bar::ScrollBarred as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::*;
use oxi::clock::Instant;
use oxi::lang::{Key, keys, tr};
use std::sync::{Arc, OnceLock};

static LOGO_PNG: &[u8] = include_bytes!("../../assets/icons/hicolor/128x128/apps/oxi.png");
const CARD_WIDTH: f32 = 400.;
/// How far a card rises while it fades in.
const CARD_RISE: f32 = 12.;

const HIGHLIGHTS: [(IconName, Key, Key); 3] = [
    (
        IconName::CodeXml,
        keys::Q_FIRST_RUN_OPEN_TITLE,
        keys::Q_FIRST_RUN_OPEN_BODY,
    ),
    (
        IconName::Monitor,
        keys::Q_FIRST_RUN_NATIVE_TITLE,
        keys::Q_FIRST_RUN_NATIVE_BODY,
    ),
    (
        IconName::MessagesSquare,
        keys::Q_FIRST_RUN_TELEGRAM_TITLE,
        keys::Q_FIRST_RUN_TELEGRAM_BODY,
    ),
];

/// Where the app starts: the onboarding on a first run, otherwise done.
/// Screenshot demos start done (they set their own step), and so does a
/// build without API credentials (its synthetic screen has no sign-in).
pub(super) fn initial_first_run(
    demo: bool,
    credentials: &Option<oxi::credentials::TelegramCredentials>,
) -> FirstRun {
    let every_launch = option_env!("OXI_ONBOARDING_EVERY_LAUNCH").is_some();
    let pending = !demo
        && credentials.is_some()
        && (every_launch
            || oxi::settings::safe_app_root()
                .is_some_and(|root| oxi::settings::first_run_pending(&root)));
    if !pending {
        return FirstRun::Done;
    }
    FirstRun::welcome(Instant::now())
}

/// The app icon, shared by the welcome card and the sign-in card.
pub(super) fn logo() -> Arc<Image> {
    static LOGO: OnceLock<Arc<Image>> = OnceLock::new();
    LOGO.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, LOGO_PNG.to_vec())))
        .clone()
}

impl OxiApp {
    /// True while onboarding is still active instead of completed.
    pub(in crate::ui) fn first_run_active(&self) -> bool {
        !matches!(self.first_run, FirstRun::Done)
    }

    /// The onboarding in place of the sign-in screen, while it runs.
    pub(super) fn first_run_view(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let now = Instant::now();
        // Frames keep coming while a card rises.
        if self.first_run.animating(now) {
            self.request_animation_tick(60, cx);
        }
        let (card, shown) = match &self.first_run {
            FirstRun::Notice { since } => (
                self.first_run_notice(cx),
                progress(elapsed_since(*since, now), CARD_IN),
            ),
            FirstRun::Highlights { since } => (
                self.first_run_highlights(cx),
                progress(elapsed_since(*since, now), CARD_IN),
            ),
            FirstRun::Style { since } => (
                self.first_run_style(cx),
                progress(elapsed_since(*since, now), CARD_IN),
            ),
            FirstRun::Done => return None,
        };
        let eased = ease_out_circ(shown);
        Some(
            div()
                .id("first-run")
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .overflow_y_scroll()
                .with_scrollbar()
                .p_6()
                .bg(cx.theme().background)
                .child(
                    div()
                        .relative()
                        .top(px(CARD_RISE * (1. - eased)))
                        .opacity(eased)
                        .child(card),
                )
                .into_any_element(),
        )
    }

    /// Show the onboarding again from the start (Settings › Advanced): the
    /// settings dialog closes so nothing sits over it, and the focus leaves
    /// it for the app.
    pub(super) fn replay_first_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_settings();
        self.first_run = FirstRun::welcome(Instant::now());
        window.focus(&self.focus_sidebar, cx);
        cx.notify();
    }

    pub(super) fn finish_first_run(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = oxi::settings::safe_app_root()
            && let Err(err) = oxi::settings::mark_first_run_done(&root)
        {
            eprintln!("oxi: could not save first_run.json: {err}");
        }
        self.first_run.finish();
        cx.notify();
    }

    fn first_run_notice(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        card()
            .child(img(ImageSource::Image(logo())).size(px(72.)))
            .child(heading(tr(keys::Q_FIRST_RUN_NOTICE_TITLE)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .text_center()
                    .child(paragraph(tr(keys::Q_FIRST_RUN_NOTICE_EARLY), muted))
                    .child(paragraph(tr(keys::Q_FIRST_RUN_NOTICE_RISK), muted)),
            )
            .child(
                div()
                    .w_full()
                    .debug_selector(|| "first-run-understand".into())
                    .child(
                        Button::new("first-run-understand")
                            .label(tr(keys::FROM_REQUEST_UNDERSTAND))
                            .primary()
                            .w_full()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.first_run.acknowledge(Instant::now());
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_center()
                    .text_color(muted)
                    .child(oxi::about::INTRO_NOTICE),
            )
    }

    fn first_run_highlights(&self, cx: &mut Context<Self>) -> Div {
        let mut rows = div().w_full().flex().flex_col().gap_5();
        for (icon, title, body) in HIGHLIGHTS {
            rows = rows.child(highlight_row(icon, tr(title), tr(body), cx));
        }
        card()
            .child(img(ImageSource::Image(logo())).size(px(72.)))
            .child(heading(tr(keys::Q_FIRST_RUN_WELCOME)))
            .child(rows)
            .child(
                div()
                    .w_full()
                    .debug_selector(|| "first-run-continue".into())
                    .child(
                        Button::new("first-run-continue")
                            .label(tr(keys::CONTINUE))
                            .primary()
                            .w_full()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.first_run.choose_style(Instant::now());
                                cx.notify();
                            })),
                    ),
            )
    }
}

pub(super) fn card() -> Div {
    div()
        .w(px(CARD_WIDTH))
        .max_w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap_6()
}

pub(super) fn heading(text: &'static str) -> impl IntoElement {
    div()
        .id("first-run-title")
        .role(Role::Heading)
        .aria_label(text)
        .text_2xl()
        .font_weight(FontWeight::SEMIBOLD)
        .text_center()
        .child(text)
}

fn paragraph(text: &'static str, color: Hsla) -> Div {
    div().text_sm().text_color(color).child(text)
}

fn highlight_row(icon: IconName, title: &'static str, body: &'static str, cx: &App) -> Div {
    div()
        .flex()
        .items_start()
        .gap_4()
        .child(
            div()
                .flex_none()
                .size(px(40.))
                .rounded_lg()
                .flex()
                .items_center()
                .justify_center()
                .bg(cx.theme().primary.opacity(0.12))
                .text_color(cx.theme().primary)
                .child(Icon::new(icon).size(px(20.))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(paragraph(body, cx.theme().muted_foreground)),
        )
}
