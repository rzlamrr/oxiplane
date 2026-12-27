//! What the tray menu does while Oxiplane is locked. A locked Oxiplane changes no
//! setting from behind the lock screen: the menu's toggles are
//! left out (disabled where the menu cannot drop an item), and a click that
//! was already on its way is refused here (docs/decisions/
//! lock-is-a-render-state.md; tdesktop hides the toggle while locked).
#![deny(clippy::indexing_slicing)]

use super::app::OxiApp;
use gpui_kit::*;
use oxi::tray::TrayToggle;

impl OxiApp {
    /// The tray icon and menu for the account on screen and the lock.
    pub(crate) fn sync_system_tray(&self) {
        oxi::tray::sync_tray(self.session(), self.refused_while_locked());
    }

    pub(crate) fn sync_system_tray_startup(&self) {
        oxi::tray::sync_tray_startup(self.session(), self.refused_while_locked());
    }

    /// A switch of the tray menu.
    pub(crate) fn toggle_from_tray(&mut self, toggle: TrayToggle, cx: &mut Context<Self>) {
        if self.refused_while_locked() {
            return;
        }
        match toggle {
            TrayToggle::Notifications => {
                let on = self.desktop_notifications_enabled();
                self.set_desktop_notifications(!on, cx);
            }
            TrayToggle::Sounds => {
                let on = self.notification_sounds_enabled();
                self.set_inapp_sounds_enabled(!on, cx);
            }
            TrayToggle::Ghost => self.set_oxi_prefs(cx, |prefs| prefs.ghost = !prefs.ghost),
            TrayToggle::Streamer => {
                self.set_oxi_prefs(cx, |prefs| prefs.streamer = !prefs.streamer);
            }
        }
    }
}
