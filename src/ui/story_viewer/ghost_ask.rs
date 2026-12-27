//! "Watch this story unseen?": with ghost mode off, opening someone's story
//! offers to turn it on first (the Oxi option, AyuGram's
//! `suggestGhostModeBeforeViewingStory`). Turned on here, it goes off again
//! once the viewer closes.
#![deny(clippy::indexing_slicing)]

use super::open::PendingStoryOpen;
use crate::ui::app::OxiApp;
use crate::ui::shell::{DialogKind, OxiShell, dialog_title};
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::*;
use oxi::clock::unix_now_secs;
use oxi::ids::AccountKey;
use oxi::lang::{keys, tr};

/// Room for the three answers in one row.
const BOX_WIDTH: f32 = 420.;

/// Ghost mode's part in watching stories.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::ui) enum StoryGhost {
    /// As the user set it.
    #[default]
    Unasked,
    /// This story waits for the answer.
    Asking(PendingStoryOpen),
    /// On for this account until the viewer closes or the account leaves
    /// the screen.
    OnWhileWatching(AccountKey),
}

impl StoryGhost {
    fn asking(&self) -> Option<PendingStoryOpen> {
        match self {
            Self::Asking(open) => Some(*open),
            Self::Unasked | Self::OnWhileWatching(_) => None,
        }
    }
}

/// What the box's buttons do; closing it opens nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    TurnOn,
    JustWatch,
    DontAskAgain,
}

impl OxiApp {
    /// Whether `open` waits for the box instead of opening now. Stepping on
    /// from a story already open asks nothing, nor do your own stories.
    pub(super) fn ask_ghost_before_story(
        &mut self,
        open: PendingStoryOpen,
        cx: &mut Context<Self>,
    ) -> bool {
        let own = self
            .session()
            .is_some_and(|session| session.my_user_id == Some(open.chat_id));
        // Stealth mode hides the view already.
        let hidden = self
            .session()
            .is_some_and(|session| session.stories.stealth.is_active(unix_now_secs()));
        let asks = self
            .current_account()
            .is_some_and(|account| oxi::oxi::sending::asks_before_story(&account));
        if own || hidden || self.stories.viewer.is_open() || !asks {
            return false;
        }
        // Where the story is going to open.
        self.as_asked_by(None, |app| {
            app.stories.ghost = StoryGhost::Asking(open);
            app.open_box(DialogKind::StoryGhost);
        });
        cx.notify();
        true
    }

    fn answer_story_ghost(&mut self, answer: Answer, cx: &mut Context<Self>) {
        let Some(open) = self.stories.ghost.asking() else {
            return;
        };
        // box-host: answered, which closes the box
        self.stories.ghost = StoryGhost::Unasked;
        match answer {
            Answer::TurnOn => {
                if let Some(account) = self.current_account() {
                    // Not saved: quitting mid-story leaves the user's choice.
                    self.apply_oxi_prefs(Some(&account), cx, |prefs| prefs.ghost = true);
                    // box-host: this stage shows no box
                    self.stories.ghost = StoryGhost::OnWhileWatching(account);
                }
            }
            Answer::JustWatch => {}
            Answer::DontAskAgain => {
                self.set_sending_prefs(cx, |prefs| prefs.ask_before_story = false);
            }
        }
        self.open_story_now(open, cx);
        cx.notify();
    }

    fn drop_story_ghost_ask(&mut self, cx: &mut Context<Self>) {
        if self.stories.ghost.asking().is_some() {
            // box-host: closes the box
            self.stories.ghost = StoryGhost::Unasked;
        }
        cx.notify();
    }

    /// Every frame with no story on its way: the viewer closed, or its story
    /// never came, so the ghost mode turned on for it ends.
    pub(super) fn end_story_ghost(&mut self, cx: &mut Context<Self>) {
        if !self.stories.viewer.is_open() {
            self.end_story_ghost_now(cx);
        }
    }

    /// The same as the account leaves the screen, its story open or not: the
    /// next account's screen knows nothing of it.
    pub(in crate::ui) fn end_story_ghost_now(&mut self, cx: &mut Context<Self>) {
        if let StoryGhost::OnWhileWatching(account) = &self.stories.ghost {
            let account = account.clone();
            // box-host: this stage shows no box
            self.stories.ghost = StoryGhost::Unasked;
            self.set_oxi_prefs_of(Some(&account), cx, |prefs| prefs.ghost = false);
        }
    }

    fn build_story_ghost_dialog(
        app: &Entity<OxiApp>,
        shell: &Entity<OxiShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            OxiShell::on_close_kind(app, shell, DialogKind::StoryGhost, |this, _, cx| {
                this.drop_story_ghost_ask(cx);
            });
        let answers = [
            ("story-ghost-on", keys::Q_OXI_STORY_ASK_ON, Answer::TurnOn),
            (
                "story-ghost-off",
                keys::Q_OXI_STORY_ASK_OFF,
                Answer::JustWatch,
            ),
            (
                "story-ghost-never",
                keys::Q_OXI_STORY_ASK_NEVER,
                Answer::DontAskAgain,
            ),
        ];
        let footer = app.update(cx, |_, cx| {
            // The first button is on the right and takes the focus, so Enter
            // presses it.
            div()
                .flex()
                .flex_row_reverse()
                .gap_2()
                .children(answers.map(|(id, label, answer)| {
                    let button = Button::new(id).label(tr(label));
                    let button = if answer == Answer::TurnOn {
                        button.primary()
                    } else {
                        button.ghost()
                    };
                    button.on_click(cx.listener(move |this, _, _, cx| {
                        this.answer_story_ghost(answer, cx);
                    }))
                }))
        });
        let ok_app = app.clone();
        dialog
            .overlay(true)
            .w(px(BOX_WIDTH))
            .title(dialog_title(tr(keys::Q_OXI_STORY_ASK_TITLE)))
            // Returning false leaves the closing to the shell, so `on_close`
            // (which drops the story) never runs after an answer.
            .on_ok(move |_, _, cx| {
                ok_app.update(cx, |app, cx| app.answer_story_ghost(Answer::TurnOn, cx));
                false
            })
            .content(move |content, _, _| {
                content.child(div().text_sm().child(tr(keys::Q_OXI_STORY_ASK_TEXT)))
            })
            .footer(footer)
            .on_close(on_close)
    }
}

crate::ui::shell::register_dialogs! {
    /// "Watch this story unseen?".
    StoryGhost => DialogSpec::new(
        3854,
        |app| app.stories.ghost.asking().is_some(),
        OxiApp::build_story_ghost_dialog,
    )
    .close(|app, _, cx| app.drop_story_ghost_ask(cx)),
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "ghost_ask_tests.rs"]
mod tests;
