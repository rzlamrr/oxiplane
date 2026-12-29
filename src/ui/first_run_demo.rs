//! Screenshot demos of the first-run onboarding: the experimental notice
//! before sign-in, then the highlights and the layout choice over the
//! signed-in app.
#![deny(clippy::indexing_slicing)]

use super::connect_ui::ConnectStage;
use super::first_run_state::{CARD_IN, FirstRun};
use super::screenshot_demo::{DemoSpec, register_demos};
use oxi::clock::Instant;
use oxi::telegram::envelope::AuthorizationState;

fn signed_out() -> (ConnectStage, String) {
    (
        ConnectStage::Shown(AuthorizationState::WaitPhoneNumber),
        "screenshot demo — first run (no live Telegram)".into(),
    )
}

register_demos![
    DemoSpec::signed_out("first-run-notice", signed_out).setup(|app, _, _| {
        let now = Instant::now();
        app.first_run = FirstRun::Notice {
            since: now.checked_sub(CARD_IN).unwrap_or(now),
        };
    }),
    DemoSpec::chat_list("first-run-highlights").setup(|app, _, _| {
        let now = Instant::now();
        app.first_run = FirstRun::Highlights {
            since: now.checked_sub(CARD_IN).unwrap_or(now),
        };
    }),
    DemoSpec::chat_list("first-run-style").setup(|app, _, _| {
        let now = Instant::now();
        app.first_run = FirstRun::Style {
            since: now.checked_sub(CARD_IN).unwrap_or(now),
        };
    }),
];
