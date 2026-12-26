//! The tray menu rows that come and go (macOS and Windows): ghost and
//! streamer mode, as chosen on the Oxi page.
#![deny(clippy::indexing_slicing)]

/// A row the user can keep out of the menu.
pub(super) struct OptionalRow {
    item: tray_icon::menu::MenuItem,
    in_menu: bool,
}

impl OptionalRow {
    pub(super) fn new(id: &str) -> Self {
        Self {
            item: tray_icon::menu::MenuItem::with_id(id, "", true, None),
            in_menu: false,
        }
    }

    /// Puts the row at `at` with these words, or takes it out. While
    /// locked (`enabled` off) it keeps its place and its last words.
    pub(super) fn sync(
        &mut self,
        menu: &tray_icon::menu::Menu,
        at: usize,
        text: Option<&str>,
        enabled: bool,
    ) {
        if let Some(text) = text {
            self.item.set_text(text);
        }
        self.item.set_enabled(enabled);
        let wanted = text.is_some() || (!enabled && self.in_menu);
        if wanted == self.in_menu {
            return;
        }
        let done = if wanted {
            menu.insert(&self.item, at)
        } else {
            menu.remove(&self.item)
        };
        match done {
            Ok(()) => self.in_menu = wanted,
            Err(error) => log::warn!("tray: could not change the menu: {error}"),
        }
    }

    /// Whether the row takes a place in the menu.
    pub(super) fn is_shown(&self) -> bool {
        self.in_menu
    }
}
