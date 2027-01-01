//! The icons that are the same in the filled set, each with its reason. A new
//! icon goes here or into the table; a test holds the two against the icons
//! Oxiplane has (`src/ui/appearance/filled_icon_tests.rs`).

const ADDED: &str = "Oxiplane's own row; no filled symbol is shipped for it";
const SPINS: &str = "turns while something loads";
const WINDOW: &str = "a button of the window, which looks as the system's do";
const STATE: &str = "its shape says which way the list is sorted, and no symbol does";

/// The icons that stay, and why.
pub const STAYS: &[(&str, &str)] = &[
    ("arrow-up-to-line", ADDED),
    ("github", "a brand's own mark"),
    ("list-filter", ADDED),
    ("loader", SPINS),
    ("loader-circle", SPINS),
    ("message-circle-dashed", ADDED),
    ("message-circle-x", ADDED),
    ("screen-share-off", ADDED),
    ("sort-ascending", STATE),
    ("sort-descending", STATE),
    ("square-slash", "no symbol for a bot's commands"),
    (
        "star-off",
        "no struck star, and it must differ from the star",
    ),
    ("window-close", WINDOW),
    ("window-maximize", WINDOW),
    ("window-minimize", WINDOW),
    ("window-restore", WINDOW),
];

/// Icons the kit brings along and Oxiplane draws nowhere.
pub const NOT_DRAWN: &[&str] = &[
    "battery",
    "battery-charging",
    "battery-full",
    "battery-low",
    "battery-medium",
    "battery-warning",
    "book-open",
    "building-2",
    "circle-alert",
    "cpu",
    "dash",
    "folder-closed",
    "frame",
    "gallery-vertical-end",
    "hard-drive",
    "heart-off",
    "inspector",
    "layout-dashboard",
    "memory-stick",
    "panel-bottom-open",
    "panel-right-close",
    "panel-right-open",
    "redo",
    "regex",
    "resize-corner",
    "square",
    "square-terminal",
    "sun",
    "thumbs-down",
    "undo",
];
