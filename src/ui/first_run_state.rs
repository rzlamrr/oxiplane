//! The first-run onboarding's state: the notice that Oxiplane is
//! experimental, then the highlights, then the layout choice, then sign-in.
//! The screen is drawn from this value alone (`ui/first_run_ui.rs`).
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
    Notice {
        since: Instant,
    },
    Highlights {
        since: Instant,
    },
    /// The layout choice: Classic or Floating. The choice itself is
    /// `AppearancePrefs::layout`; the stage only says this card is up.
    /// Start Messaging, Enter or Escape finish; a replay replaces it; it
    /// holds no task, so the window closing drops it.
    Style {
        since: Instant,
    },
    /// Finished, or never needed: the sign-in screen shows.
    #[default]
    Done,
}

impl FirstRun {
    /// The onboarding from its start.
    pub(super) fn welcome(now: Instant) -> Self {
        Self::Notice { since: now }
    }

    /// The notice was acknowledged.
    pub(super) fn acknowledge(&mut self, now: Instant) {
        if matches!(self, Self::Notice { .. }) {
            *self = Self::Highlights { since: now };
        }
    }

    /// Continue from the highlights to the layout choice.
    pub(super) fn choose_style(&mut self, now: Instant) {
        if matches!(self, Self::Highlights { .. }) {
            *self = Self::Style { since: now };
        }
    }

    /// The layout card is up.
    pub(super) fn in_style(&self) -> bool {
        matches!(self, Self::Style { .. })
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
            Self::Done => false,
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
        assert!(!first_run.in_style(), "not from the notice");
        first_run.acknowledge(now);
        assert!(matches!(first_run, FirstRun::Highlights { .. }));
        first_run.acknowledge(now);
        assert!(
            matches!(first_run, FirstRun::Highlights { .. }),
            "only the notice acknowledges"
        );
        first_run.choose_style(now);
        assert!(first_run.in_style());
        first_run.acknowledge(now);
        assert!(first_run.in_style(), "the notice is long gone");
        first_run.finish();
        assert!(matches!(first_run, FirstRun::Done));
    }

    /// Every card rises once and asks for frames only while it rises.
    #[test]
    fn each_card_rises_once() {
        let now = Instant::now();
        let rising = now + CARD_IN.saturating_sub(Duration::from_millis(1));
        let mut first_run = FirstRun::welcome(now);
        assert!(first_run.animating(rising) && !first_run.animating(now + CARD_IN));
        first_run.acknowledge(now);
        assert!(first_run.animating(rising) && !first_run.animating(now + CARD_IN));
        first_run.choose_style(now);
        assert!(first_run.animating(rising) && !first_run.animating(now + CARD_IN));
        first_run.finish();
        assert!(!first_run.animating(now));
    }
}
