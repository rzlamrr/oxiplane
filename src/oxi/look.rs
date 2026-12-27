//! The look options that follow AyuGram Desktop's (`ayu_settings.h`; the code
//! is Oxiplane's own): the font of code, bubble and avatar corners, the marks of
//! edited and deleted messages, and which buttons the main menu, the message
//! box and the message menu show.
//!
//! Saved in `oxi_look.json` and read from anywhere through a process-wide
//! copy. Every default is Oxiplane without these options. The UI draws them in
//! `ui::oxi_look`.
use crate::main_menu::Entry;
use crate::settings::{AccountPaths, load_json_prefs, save_json_prefs};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeSet;
use std::sync::{Arc, PoisonError, RwLock};

const FILE: &str = "oxi_look.json";

/// The largest bubble radius offered, in px.
pub const BUBBLE_RADIUS_MAX: u8 = 16;
/// The avatar setting at which avatars are circles.
pub const AVATAR_CORNERS_MAX: u8 = 23;
/// The longest mark kept, in characters: it shares the time's line.
pub const MARK_MAX_CHARS: usize = 16;

/// How edited and deleted messages are marked beside their time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkStyle {
    /// Words: the user's own, or "edited" and "deleted".
    #[default]
    Text,
    /// A small pencil or trash can.
    Icon,
}

/// When a part of the message menu shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuVisibility {
    Hidden,
    #[default]
    Visible,
    /// Only when the menu is opened with Ctrl or Shift held.
    WithModifier,
}

impl MenuVisibility {
    pub const ALL: [Self; 3] = [Self::Visible, Self::Hidden, Self::WithModifier];

    /// Whether the row shows in a menu opened with (`extended`) or without
    /// the modifier held.
    pub fn shows(self, extended: bool) -> bool {
        match self {
            Self::Hidden => false,
            Self::Visible => true,
            Self::WithModifier => extended,
        }
    }
}

/// A button of the message box that can be hidden. Hiding one removes only
/// the button: files still drop and paste, `/` still opens the commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComposerButton {
    Attach,
    Emoji,
    Formatting,
    Commands,
    Microphone,
    AiEditor,
}

impl ComposerButton {
    pub const ALL: [Self; 6] = [
        Self::Attach,
        Self::Emoji,
        Self::Formatting,
        Self::Commands,
        Self::Microphone,
        Self::AiEditor,
    ];
}

/// The main menu tiles that can be hidden. Settings always shows, so what
/// was hidden can be brought back; the archive's tiles follow the setting
/// that moves the archive to the menu.
pub const HIDEABLE_MENU_ENTRIES: [Entry; 13] = [
    Entry::MyProfile,
    Entry::MyStories,
    Entry::EmojiStatus,
    Entry::NewGroup,
    Entry::NewChannel,
    Entry::Contacts,
    Entry::Calls,
    Entry::Communities,
    Entry::MyGroups,
    Entry::MyChannels,
    Entry::Downloads,
    Entry::MarkRead,
    Entry::Accounts,
];

/// The appearance extras. Every default is the look without them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookOptions {
    /// The font of code; empty = the platform's.
    pub mono_font: String,
    /// The bubbles' radius in px, or `None` for the theme's own.
    pub bubble_radius: Option<u8>,
    /// The last bubble of a run is as round at
    /// the sender's side as elsewhere.
    pub remove_bubble_tail: bool,
    /// 0 square to [`AVATAR_CORNERS_MAX`] circle.
    pub avatar_corners: u8,
    /// Pictures of groups with topics take the shape of every other picture
    /// instead of squarer corners.
    pub same_forum_corners: bool,
    /// Empty = "edited" in the interface language.
    pub edited_mark: String,
    /// Empty = "deleted" in the interface language.
    pub deleted_mark: String,
    pub mark_style: MarkStyle,
    /// The reaction strip above the message menu.
    pub menu_reactions: MenuVisibility,
    /// The "N Seen" / "N Reacted" and date rows of the message menu.
    pub menu_views: MenuVisibility,
    #[serde(deserialize_with = "known")]
    pub hidden_menu_entries: BTreeSet<Entry>,
    /// The switches under the main menu's tiles.
    pub hide_night_mode: bool,
    pub hide_ghost_mode: bool,
    pub show_streamer_mode: bool,
    /// The same two in the tray icon's menu.
    pub hide_tray_ghost: bool,
    pub show_tray_streamer: bool,
    #[serde(deserialize_with = "known")]
    pub hidden_composer_buttons: BTreeSet<ComposerButton>,
}

impl Default for LookOptions {
    fn default() -> Self {
        Self {
            mono_font: String::new(),
            bubble_radius: None,
            remove_bubble_tail: false,
            avatar_corners: AVATAR_CORNERS_MAX,
            same_forum_corners: false,
            edited_mark: String::new(),
            deleted_mark: String::new(),
            mark_style: MarkStyle::Text,
            menu_reactions: MenuVisibility::Visible,
            menu_views: MenuVisibility::Visible,
            hidden_menu_entries: BTreeSet::new(),
            hide_night_mode: false,
            hide_ghost_mode: false,
            show_streamer_mode: false,
            hide_tray_ghost: false,
            show_tray_streamer: false,
            hidden_composer_buttons: BTreeSet::new(),
        }
    }
}

/// The names this build knows; one from a newer build is skipped, so the
/// rest of the file still loads.
fn known<'de, D, T>(deserializer: D) -> Result<BTreeSet<T>, D::Error>
where
    D: Deserializer<'de>,
    T: for<'a> Deserialize<'a> + Ord,
{
    let names = Vec::<serde_json::Value>::deserialize(deserializer)?;
    Ok(names
        .into_iter()
        .filter_map(|name| serde_json::from_value(name).ok())
        .collect())
}

/// A mark as it is kept: one line, trimmed, at most [`MARK_MAX_CHARS`].
pub fn clean_mark(text: &str) -> String {
    let line: String = text.chars().filter(|c| !c.is_control()).collect();
    line.trim().chars().take(MARK_MAX_CHARS).collect()
}

/// The corner radius of an avatar `size` wide at setting `corners`.
pub fn avatar_radius(corners: u8, size: f32) -> f32 {
    let share = f32::from(corners.min(AVATAR_CORNERS_MAX)) / f32::from(AVATAR_CORNERS_MAX);
    size / 2. * share
}

/// How far the edge of a rounded square is from its centre in the direction
/// (`cos`, `sin`): what a story ring follows around an avatar that is not a
/// circle. `half` is half the square's side, `radius` its corners'.
pub fn rounded_edge_distance(half: f32, radius: f32, cos: f32, sin: f32) -> f32 {
    let (cos, sin) = (cos.abs(), sin.abs());
    let radius = radius.clamp(0., half);
    // Where the ray leaves the square, ignoring the corners.
    let straight = half / cos.max(sin).max(f32::EPSILON);
    let inner = half - radius;
    if straight * cos <= inner || straight * sin <= inner {
        return straight;
    }
    // In a corner: the ray meets the circle around (inner, inner).
    let along = inner * (cos + sin);
    let off = 2. * inner * inner - radius * radius;
    along + (along * along - off).max(0.).sqrt()
}

impl LookOptions {
    /// Bring values from a hand-edited file into range.
    pub fn sanitize(&mut self) {
        self.mono_font = crate::font_choice::clean_family(&self.mono_font);
        self.bubble_radius = self.bubble_radius.map(|r| r.min(BUBBLE_RADIUS_MAX));
        self.avatar_corners = self.avatar_corners.min(AVATAR_CORNERS_MAX);
        self.edited_mark = clean_mark(&self.edited_mark);
        self.deleted_mark = clean_mark(&self.deleted_mark);
        self.hidden_menu_entries
            .retain(|entry| HIDEABLE_MENU_ENTRIES.contains(entry));
    }

    /// Whether text takes the same room with either: the code font and the
    /// marks change where lines wrap, the rest does not.
    pub fn same_text_sizes(&self, other: &Self) -> bool {
        self.mono_font == other.mono_font
            && self.edited_mark == other.edited_mark
            && self.deleted_mark == other.deleted_mark
            && self.mark_style == other.mark_style
    }

    pub fn shows_night_mode(&self) -> bool {
        !self.hide_night_mode
    }

    pub fn shows_ghost_mode(&self) -> bool {
        !self.hide_ghost_mode
    }

    /// Whether the main menu has a switch under its tiles.
    pub fn shows_a_switch(&self) -> bool {
        self.shows_night_mode() || self.shows_ghost_mode() || self.show_streamer_mode
    }

    pub fn shows_entry(&self, entry: Entry) -> bool {
        !self.hidden_menu_entries.contains(&entry)
    }

    pub fn show_entry(&mut self, entry: Entry, show: bool) {
        if show {
            self.hidden_menu_entries.remove(&entry);
        } else if HIDEABLE_MENU_ENTRIES.contains(&entry) {
            self.hidden_menu_entries.insert(entry);
        }
    }

    pub fn shows_button(&self, button: ComposerButton) -> bool {
        !self.hidden_composer_buttons.contains(&button)
    }

    pub fn show_button(&mut self, button: ComposerButton, show: bool) {
        if show {
            self.hidden_composer_buttons.remove(&button);
        } else {
            self.hidden_composer_buttons.insert(button);
        }
    }
}

/// `None` until the app installs the saved options: the defaults.
static CURRENT: RwLock<Option<Arc<LookOptions>>> = RwLock::new(None);

thread_local! {
    /// This thread's own copy, once it is isolated.
    static LOCAL: std::cell::RefCell<Option<Arc<LookOptions>>> =
        const { std::cell::RefCell::new(None) };
}

/// Keep the options for the calling thread alone from now on, at their
/// defaults: tests run in parallel on threads of their own.
#[doc(hidden)]
pub fn isolate_for_tests() {
    let _ = LOCAL.try_with(|local| local.replace(Some(Arc::default())));
}

fn local() -> Option<Arc<LookOptions>> {
    LOCAL
        .try_with(|local| {
            let copy = local.take();
            local.replace(copy.clone());
            copy
        })
        .ok()
        .flatten()
}

/// The options now.
pub fn current() -> Arc<LookOptions> {
    local()
        .or_else(|| {
            CURRENT
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        })
        .unwrap_or_default()
}

/// Replace the options for this process; [`save`] persists them.
pub fn set(options: LookOptions) {
    let options = Arc::new(options);
    if local().is_some() {
        let _ = LOCAL.try_with(|local| local.replace(Some(options)));
    } else {
        *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = Some(options);
    }
}

/// The saved options, in range; a missing or corrupt file reads as the
/// defaults.
pub fn load(paths: &AccountPaths) -> LookOptions {
    let mut options: LookOptions = load_json_prefs(paths, FILE);
    options.sanitize();
    options
}

pub fn save(paths: &AccountPaths, options: &LookOptions) {
    save_json_prefs(paths, FILE, options);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> LookOptions {
        let mut options: LookOptions = serde_json::from_str(json).unwrap();
        options.sanitize();
        options
    }

    #[test]
    fn a_missing_value_changes_nothing() {
        assert_eq!(parse("{}"), LookOptions::default());
        assert!(
            crate::main_menu::entries(crate::main_menu::ArchiveInMenu::OnlyHere)
                .iter()
                .all(|e| LookOptions::default().shows_entry(*e))
        );
    }

    #[test]
    fn hand_edited_values_are_brought_into_range() {
        let options = parse(
            r#"{"bubble_radius": 90, "avatar_corners": 200, "mono_font": " Fira\nCode ",
                "edited_mark": "  a mark far too long for the line  ",
                "hidden_menu_entries": ["my_profile", "settings", "from_a_newer_build"],
                "hidden_composer_buttons": ["emoji", "teleport"]}"#,
        );
        assert_eq!(options.bubble_radius, Some(BUBBLE_RADIUS_MAX));
        assert_eq!(options.avatar_corners, AVATAR_CORNERS_MAX);
        assert_eq!(options.mono_font, "FiraCode");
        assert_eq!(options.edited_mark.chars().count(), MARK_MAX_CHARS);
        assert!(!options.shows_entry(Entry::MyProfile));
        assert!(options.shows_entry(Entry::Settings), "never hidden");
        assert!(!options.shows_button(ComposerButton::Emoji));
        assert_eq!(options.hidden_composer_buttons.len(), 1);
    }

    #[test]
    fn choices_survive_a_save() {
        let mut options = LookOptions {
            bubble_radius: Some(0),
            avatar_corners: 7,
            same_forum_corners: true,
            mark_style: MarkStyle::Icon,
            menu_views: MenuVisibility::WithModifier,
            ..LookOptions::default()
        };
        options.show_entry(Entry::NewGroup, false);
        options.show_entry(Entry::Settings, false);
        options.show_button(ComposerButton::Microphone, false);
        let json = serde_json::to_string(&options).unwrap();
        assert_eq!(parse(&json), options);
        assert!(options.shows_entry(Entry::Settings));
        options.show_entry(Entry::NewGroup, true);
        options.show_button(ComposerButton::Microphone, true);
        assert!(options.hidden_menu_entries.is_empty());
        assert!(options.hidden_composer_buttons.is_empty());
    }

    #[test]
    fn a_modifier_row_needs_the_modifier() {
        let shown = MenuVisibility::ALL.map(|v| (v.shows(false), v.shows(true)));
        assert_eq!(shown, [(true, true), (false, false), (false, true)]);
    }

    #[test]
    fn avatars_go_from_square_to_circle() {
        assert_eq!(avatar_radius(0, 46.), 0.);
        assert_eq!(avatar_radius(AVATAR_CORNERS_MAX, 46.), 23.);
        assert_eq!(avatar_radius(AVATAR_CORNERS_MAX, 32.), 16.);
        assert_eq!(avatar_radius(10, 46.), 10.);
    }

    #[test]
    fn a_ring_follows_the_avatars_edge() {
        let at = |radius: f32, degrees: f32| {
            let angle = degrees.to_radians();
            rounded_edge_distance(20., radius, angle.cos(), angle.sin())
        };
        // A circle is as far away in every direction.
        for degrees in [0., 30., 45., 90., 200., 315.] {
            assert!((at(20., degrees) - 20.).abs() < 1e-3, "{degrees}");
        }
        // A square's corner is further than its side.
        assert!((at(0., 45.) - 20. * std::f32::consts::SQRT_2).abs() < 1e-3);
        assert!((at(0., 180.) - 20.).abs() < 1e-3);
        // A rounded corner is in between, and the sides stay put.
        let corner = 10. * std::f32::consts::SQRT_2 + 10.;
        assert!((at(10., 45.) - corner).abs() < 1e-3);
        assert!((at(10., 270.) - 20.).abs() < 1e-3);
    }
}
