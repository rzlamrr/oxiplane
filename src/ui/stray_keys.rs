//! Typing and pasting with no text field focused.
//!
//! In Telegram Desktop a key that nothing else takes still goes somewhere:
//! with a chat open `HistoryWidget::keyPressEvent` hands it to the message
//! field (`InputField::tryProcessKeyInput`), and in the chat list
//! `Dialogs::Widget::redirectKeyToSearch` starts a search with it. Paste
//! follows the same rule as typing, so a file copied elsewhere goes into the
//! chat right after it was opened or its history was clicked.
//!
//! The keys arrive through a keystroke observer: it runs after every binding
//! and key handler, and also when no element has focus at all.
#![deny(clippy::indexing_slicing)]

use super::app::{OxiApp, PaneMode};
use super::chat_list_keys::CHAT_LIST_CONTEXT;
use super::window_keys::KeyWindow;
use gpui_kit::component::input::Paste;
use gpui_kit::*;

/// What an unclaimed key asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum StrayKey {
    Typed(SharedString),
    Paste,
}

/// The field an unclaimed key goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StrayTarget {
    Composer,
    Search,
}

fn stray_key(keystroke: &Keystroke, cx: &App) -> Option<StrayKey> {
    let mods = keystroke.modifiers;
    if keystroke.key == "v" && mods.secondary(cx) && mods.number_of_modifiers() == 1 {
        return Some(StrayKey::Paste);
    }
    if keystroke.key == "insert" && mods.shift && mods.number_of_modifiers() == 1 {
        return Some(StrayKey::Paste);
    }
    if mods.control || mods.alt || mods.platform || mods.function {
        return None;
    }
    // A space alone plays media, presses a button or scrolls; it starts no
    // text.
    let text = keystroke.key_char.as_deref()?;
    (!text.trim().is_empty() && !text.chars().any(char::is_control))
        .then(|| StrayKey::Typed(text.to_owned().into()))
}

/// Listens to every keystroke of the app's windows.
pub(in crate::ui) fn observe_stray_keys(cx: &mut Context<OxiApp>) {
    cx.observe_keystrokes(|this, event, window, cx| {
        if event.action.is_none() && !this.refused_while_locked() {
            this.take_stray_key(&event.keystroke, window, cx);
        }
    })
    .detach();
}

impl OxiApp {
    fn take_stray_key(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = stray_key(keystroke, cx) else {
            return;
        };
        if window.focused_text_input() || self.key_window(window) == KeyWindow::Other {
            return;
        }
        let scope = self.window_scope_of(window);
        let taken = self.in_window_scope(scope, cx, |app, cx| {
            let Some(target) = app.stray_target(window, cx) else {
                return false;
            };
            match target {
                StrayTarget::Composer => app.stray_to_composer(key, window, cx),
                StrayTarget::Search => app.stray_to_search(key, window, cx),
            }
        });
        if taken == Some(true) {
            cx.stop_propagation();
        }
    }

    /// Where the key goes in the window in place; `None` while something
    /// over the chats owns the keyboard.
    fn stray_target(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<StrayTarget> {
        if self.history_overlay_blocked(window, cx) || self.recording_here() {
            return None;
        }
        let open = self.session()?.open_chat_id().is_some();
        let in_list = Self::focus_is_within(window, &[CHAT_LIST_CONTEXT]);
        if open && !in_list && self.composer_available(self.pane_mode()) {
            return Some(StrayTarget::Composer);
        }
        // The search is the main window's; a chat window's keys stay in it.
        (!self.windows.in_window() && self.pane_mode() == PaneMode::Ready)
            .then_some(StrayTarget::Search)
    }

    fn stray_to_composer(
        &mut self,
        key: StrayKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.composer.update(cx, |input, cx| {
            input.focus(window, cx);
            if let StrayKey::Typed(text) = &key {
                input.insert(text.clone(), window, cx);
            }
        });
        if key == StrayKey::Paste {
            // The same path as a paste into a focused field: files and
            // pictures are attached, text is inserted.
            window.dispatch_action(Box::new(Paste), cx);
        }
        true
    }

    fn stray_to_search(
        &mut self,
        key: StrayKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let text = match key {
            StrayKey::Typed(text) => text,
            StrayKey::Paste => {
                if oxi::agent::ui_driver::guard::refuse_clipboard_if_injecting() {
                    return true;
                }
                let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
                    return false;
                };
                let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if line.is_empty() {
                    return false;
                }
                line.into()
            }
        };
        self.open_search_ui(window, cx);
        self.search_ui
            .input
            .update(cx, |input, cx| input.insert(text, window, cx));
        true
    }
}
