//! The tray icon's menu: what it offers, in which words, and what a click
//! on it asks for. The same on every platform (tdesktop's tray menu:
//! Open / Disable notifications / Quit, plus Oxiplane's lock, sounds, ghost
//! and streamer mode rows);
//! the backends in `super` and [`crate::tray_sni`] only draw it.
//!
//! A click arrives on whatever thread and in whatever native callback the
//! OS uses, so it only records a [`TrayAction`] and pokes
//! `wake::CHROME`; the UI's chrome loop runs it later, never from inside
//! the callback.

use crate::lang::{keys, tr};
use crate::state::Session;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Open,
    /// Lock behind the local passcode (opens the passcode settings when
    /// none is set).
    Lock,
    /// One of the switches: see [`TrayToggle`].
    Toggle(TrayToggle),
    /// Quit for good: never hides to the tray, whatever closing does.
    Quit,
}

/// A switch the menu flips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayToggle {
    /// tdesktop tray "Disable notifications" / "Enable notifications".
    Notifications,
    /// Oxiplane's "Disable/Enable notification sounds" (tdesktop "Play sound").
    Sounds,
    /// Ghost mode (`oxi::prefs`), as in AyuGram's tray menu.
    Ghost,
    /// Streamer mode, the same.
    Streamer,
}

/// The tray menu's toggles: shown with the labels of the settings they flip,
/// or left out while Oxiplane is locked (tdesktop hides the notifications
/// toggle under the lock; a locked Oxiplane changes no setting).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayToggles {
    Hidden,
    Shown {
        notifications: bool,
        sounds: bool,
        /// None where the user keeps the row out of the menu.
        ghost: Option<bool>,
        streamer: Option<bool>,
    },
}

impl TrayToggles {
    /// The toggles for the account on screen: none while `locked`.
    pub fn for_session(session: Option<&Session>, locked: bool) -> Self {
        if locked {
            return TrayToggles::Hidden;
        }
        let look = crate::oxi::look::current();
        let prefs = session.map_or_else(crate::oxi::shared_prefs, |session| {
            crate::oxi::prefs(&session.account)
        });
        TrayToggles::Shown {
            ghost: (!look.hide_tray_ghost).then_some(prefs.ghost),
            streamer: look.show_tray_streamer.then_some(prefs.streamer),
            notifications: session.is_none_or(|s| s.settings.desktop_notifications),
            sounds: session.is_none_or(|s| s.settings.inapp_sounds_enabled),
        }
    }
}

/// Tray menu label of the notifications toggle: what a click does to it.
pub fn notifications_label(enabled: bool) -> &'static str {
    if enabled {
        tr(keys::Q_MISC_DISABLE_NOTIFICATIONS)
    } else {
        tr(keys::Q_MISC_ENABLE_NOTIFICATIONS)
    }
}

/// Tray menu label of the notification sounds toggle.
pub fn sounds_label(enabled: bool) -> &'static str {
    if enabled {
        tr(keys::Q_MISC_DISABLE_NOTIFICATION_SOUNDS)
    } else {
        tr(keys::Q_MISC_ENABLE_NOTIFICATION_SOUNDS)
    }
}

/// Tray menu label of the ghost mode toggle.
pub fn ghost_label(enabled: bool) -> &'static str {
    tr(if enabled {
        keys::Q_OXI_TRAY_GHOST_OFF
    } else {
        keys::Q_OXI_TRAY_GHOST_ON
    })
}

/// Tray menu label of the streamer mode toggle.
pub fn streamer_label(enabled: bool) -> &'static str {
    tr(if enabled {
        keys::Q_OXI_TRAY_STREAMER_OFF
    } else {
        keys::Q_OXI_TRAY_STREAMER_ON
    })
}

/// The labels of the toggles while they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToggleTexts {
    pub notifications: &'static str,
    pub sounds: &'static str,
    pub ghost: Option<&'static str>,
    pub streamer: Option<&'static str>,
}

/// Every label of the tray menu in the interface language. Built on each
/// tray sync, so a language switch or a flipped toggle reaches the menu
/// already up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayMenuTexts {
    pub open: &'static str,
    pub lock: &'static str,
    /// None while the toggles are left out.
    pub toggles: Option<ToggleTexts>,
    pub quit: &'static str,
}

impl TrayMenuTexts {
    pub fn new(toggles: TrayToggles) -> Self {
        Self {
            open: tr(keys::Q_MISC_OPEN_OXI),
            lock: tr(keys::Q_PREFS_LOCK_OXI),
            toggles: match toggles {
                TrayToggles::Hidden => None,
                TrayToggles::Shown {
                    notifications,
                    sounds,
                    ghost,
                    streamer,
                } => Some(ToggleTexts {
                    notifications: notifications_label(notifications),
                    sounds: sounds_label(sounds),
                    ghost: ghost.map(ghost_label),
                    streamer: streamer.map(streamer_label),
                }),
            },
            quit: tr(keys::Q_MISC_QUIT_OXI),
        }
    }
}

/// Ids of the native menu's items (`tray-icon` on macOS and Windows).
pub const OPEN_ID: &str = "oxi-tray-open";
pub const LOCK_ID: &str = "oxi-tray-lock";
pub const NOTIFICATIONS_ID: &str = "oxi-tray-notifications";
pub const SOUNDS_ID: &str = "oxi-tray-sounds";
pub const GHOST_ID: &str = "oxi-tray-ghost";
pub const STREAMER_ID: &str = "oxi-tray-streamer";
pub const QUIT_ID: &str = "oxi-tray-quit";

/// The action of the native menu item `id`; none for an id not Oxiplane's.
pub fn menu_action(id: &str) -> Option<TrayAction> {
    match id {
        OPEN_ID => Some(TrayAction::Open),
        LOCK_ID => Some(TrayAction::Lock),
        NOTIFICATIONS_ID => Some(TrayAction::Toggle(TrayToggle::Notifications)),
        SOUNDS_ID => Some(TrayAction::Toggle(TrayToggle::Sounds)),
        GHOST_ID => Some(TrayAction::Toggle(TrayToggle::Ghost)),
        STREAMER_ID => Some(TrayAction::Toggle(TrayToggle::Streamer)),
        QUIT_ID => Some(TrayAction::Quit),
        _ => None,
    }
}
