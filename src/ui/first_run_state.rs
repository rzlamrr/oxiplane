//! The first-run onboarding's state: the notice that Oxiplane is
//! experimental, then sign-in, then the highlights and the layout choice
//! over the signed-in app. The screen is drawn from this value alone
//! (`ui/first_run_ui.rs`).
#![deny(clippy::indexing_slicing)]

use super::motion::elapsed_since;
use oxi::clock::Instant;
use std::time::Duration;

/// How long a card takes to rise into place.
pub(super) const CARD_IN: Duration = Duration::from_millis(320);

/// The onboarding's stage.
#[derive(Default)]
pub(super) enum FirstRun {
    /// The notice that Oxiplane is experimental: where the onboarding
    /// starts, and where a replay starts it again.
    Notice { since: Instant },
    /// The notice was acknowledged and the sign-in screen shows. Signing in
    /// leaves it ([`FirstRun::follow`]).
    SignIn,
    /// The welcome card over the signed-in app. Continue or Escape leads to
    /// the layout choice; signing out goes back to `SignIn`.
    Highlights { since: Instant },
    /// The layout choice, Classic or Floating, over the app that shows it.
    /// The choice itself is `AppearancePrefs::layout`; the stage only says
    /// this card is up. Start Messaging or Escape finish; signing out goes
    /// back to `SignIn`; a replay replaces it; it holds no task, so the
    /// window closing drops it.
    Style { since: Instant },
    /// Finished, or never needed.
    #[default]
    Done,
}

impl FirstRun {
    /// The onboarding from its start.
    pub(super) fn welcome(now: Instant) -> Self {
        Self::Notice { since: now }
    }

    /// The notice was acknowledged: sign-in is next, or the highlights when
    /// an account is signed in already (a replay, or a run quit after
    /// sign-in).
    pub(super) fn acknowledge(&mut self, signed_in: bool, now: Instant) {
        if matches!(self, Self::Notice { .. }) {
            *self = Self::SignIn;
            self.follow(signed_in, now);
        }
    }

    /// Follow the account on screen: the cards need the signed-in app
    /// behind them. Returns whether the cards came up.
    pub(super) fn follow(&mut self, signed_in: bool, now: Instant) -> bool {
        match (&*self, signed_in) {
            (Self::SignIn, true) => {
                *self = Self::Highlights { since: now };
                true
            }
            (Self::Highlights { .. } | Self::Style { .. }, false) => {
                *self = Self::SignIn;
                false
            }
            _ => false,
        }
    }

    /// Continue from the highlights to the layout choice.
    pub(super) fn choose_style(&mut self, now: Instant) {
        if matches!(self, Self::Highlights { .. }) {
            *self = Self::Style { since: now };
        }
    }

    /// One of the cards over the signed-in app is up.
    pub(super) fn in_cards(&self) -> bool {
        matches!(self, Self::Highlights { .. } | Self::Style { .. })
    }

    pub(super) fn finish(&mut self) {
        *self = Self::Done;
    }

    /// The stage's card is still rising into place.
    pub(super) fn animating(&self, now: Instant) -> bool {
        match self {
            Self::Notice { since } | Self::Highlights { since } | Self::Style { since } => {
                elapsed_since(*since, now) < CARD_IN
            }
            Self::SignIn | Self::Done => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CARD_IN, FirstRun};
    use oxi::clock::Instant;
    use std::time::Duration;

    #[test]
    fn the_steps_follow_in_order() {
        let now = Instant::now();
        let mut first_run = FirstRun::welcome(now);
        assert!(matches!(first_run, FirstRun::Notice { .. }));
        first_run.choose_style(now);
        assert!(
            matches!(first_run, FirstRun::Notice { .. }),
            "not from the notice"
        );
        assert!(
            !first_run.follow(true, now),
            "the notice waits for its button"
        );
        first_run.acknowledge(false, now);
        assert!(matches!(first_run, FirstRun::SignIn));
        assert!(!first_run.follow(false, now), "still signing in");
        assert!(matches!(first_run, FirstRun::SignIn));
        assert!(first_run.follow(true, now), "signed in");
        assert!(matches!(first_run, FirstRun::Highlights { .. }));
        assert!(!first_run.follow(true, now), "once");
        first_run.acknowledge(false, now);
        assert!(
            matches!(first_run, FirstRun::Highlights { .. }),
            "only the notice acknowledges"
        );
        first_run.choose_style(now);
        assert!(matches!(first_run, FirstRun::Style { .. }));
        first_run.finish();
        assert!(matches!(first_run, FirstRun::Done));
    }

    #[test]
    fn a_signed_in_account_goes_from_the_notice_to_the_highlights() {
        let now = Instant::now();
        let mut first_run = FirstRun::welcome(now);
        first_run.acknowledge(true, now);
        assert!(matches!(first_run, FirstRun::Highlights { .. }));
    }

    #[test]
    fn signing_out_under_a_card_waits_for_the_next_sign_in() {
        let now = Instant::now();
        for mut first_run in [
            FirstRun::Highlights { since: now },
            FirstRun::Style { since: now },
        ] {
            assert!(!first_run.follow(false, now));
            assert!(matches!(first_run, FirstRun::SignIn));
            assert!(first_run.follow(true, now));
        }
        let mut done = FirstRun::Done;
        assert!(!done.follow(false, now) && !done.follow(true, now));
        assert!(matches!(done, FirstRun::Done), "finished stays finished");
    }

    /// Every card rises once and asks for frames only while it rises.
    #[test]
    fn each_card_rises_once() {
        let now = Instant::now();
        let rising = now + CARD_IN.saturating_sub(Duration::from_millis(1));
        let mut first_run = FirstRun::welcome(now);
        assert!(first_run.animating(rising) && !first_run.animating(now + CARD_IN));
        first_run.acknowledge(true, now);
        assert!(first_run.animating(rising) && !first_run.animating(now + CARD_IN));
        first_run.choose_style(now);
        assert!(first_run.animating(rising) && !first_run.animating(now + CARD_IN));
        first_run.finish();
        assert!(!first_run.animating(now));
    }
}
