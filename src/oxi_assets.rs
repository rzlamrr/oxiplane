//! The asset source: gpui-kit's bundle plus the extra Lucide icons Oxiplane
//! uses. Kept out of `main.rs` so new icons do not grow it.

// The icons the UI uses beyond the kit's default set (not all of Lucide).
gpui_kit::assets::icon_assets!(
    OxiIcons,
    [
        X,
        // Add Story: the search field button, the profile tile and the
        // story menu's Post Story.
        CirclePlus,
        Languages,
        CircleDashed,
        RadioTower,
        ContactRound,
        CircleQuestionMark,
        Captions,
        TextSearch,
        RotateCcw,
        AtSign,
        Paperclip,
        FaceSlightlySmiling,
        Mic,
        Video,
        Send,
        Pin,
        CheckCheck,
        BellOff,
        ALargeSmall,
        Reply,
        Pencil,
        Trash,
        Phone,
        AudioLines,
        Lock,
        // The story editor's unlocked background video.
        LockOpen,
        UserPlus,
        UserX,
        Image,
        Film,
        File,
        ChartBar,
        SquarePlay,
        Timer,
        Play,
        Pause,
        ArrowDown,
        FolderOpen,
        FileText,
        Camera,
        Users,
        Shield,
        Link,
        UserCheck,
        Megaphone,
        PenLine,
        ShieldCheck,
        MessagesSquare,
        // The Oxiplane chat menu: to the beginning, kept and own messages.
        ArrowUpToLine,
        ListFilter,
        MessageCircleDashed,
        MessageCircleX,
        ScreenShareOff,
        Hand,
        LogOut,
        RotateCw,
        Forward,
        Gift,
        Download,
        MessageSquare,
        ChevronLeft,
        ChevronRight,
        Clock,
        ArrowDownAZ,
        CalendarClock,
        ListClock,
        Star,
        Volume2,
        VolumeX,
        Volume1,
        Gauge,
        SkipBack,
        SkipForward,
        Repeat,
        Repeat1,
        Shuffle,
        ArrowDownUp,
        PictureInPicture2,
        // Picture-in-Picture's back-to-viewer button (tdesktop `pipEnlargeIcon`).
        Maximize2,
        Bookmark,
        Bot,
        Quote,
        Copy,
        CircleCheck,
        PinOff,
        CircleStop,
        EllipsisVertical,
        PanelRight,
        List,
        Archive,
        ArchiveRestore,
        Bell,
        Eraser,
        Ban,
        Flag,
        ListChecks,
        MessageSquareDot,
        // The live story's comments, while they are hidden.
        MessageSquareOff,
        Crop,
        Undo2,
        MicOff,
        PanelTop,
        VideoOff,
        ScreenShare,
        BadgeCheck,
        Sticker,
        Cake,
        Images,
        Share2,
        NotebookPen,
        Contact,
        Keyboard,
        MousePointer2,
        KeyboardOff,
        SquareSlash,
        Cat,
        Book,
        Banknote,
        Gamepad2,
        Lightbulb,
        Music,
        Luggage,
        Dumbbell,
        GraduationCap,
        Plane,
        MessageCircle,
        Crown,
        Flower,
        House,
        Drama,
        PartyPopper,
        TrendingUp,
        Briefcase,
        BellPlus,
        Tag,
        TagX,
        FaceSlightlySmilingPlus,
        Zap,
        MapPin,
        Link,
        MessageSquareHeart,
        // Revenue and affiliate pages (`ui::earn`).
        Handshake,
        Percent,
        Coins,
        Gem,
        ChartColumn,
        ArrowUpRight,
        // Video editor bar (`ui::video_editor_controls`).
        RotateCwSquare,
        FlipHorizontal2,
        // Suggested posts (`ui::suggested_posts_*`).
        CircleDollarSign,
        // Passkeys (`ui::security::passkeys`).
        UserKey,
        ScanFace,
        // First-run highlights (`ui::first_run_ui`).
        CodeXml,
        Monitor,
        // The QR code box (`ui::peer_qr`).
        QrCode,
        TimerOff,
        // Send Location's Show my location (`ui::location_picker`).
        LocateFixed,
        // The options of a reply (`ui::reply_options_ui`).
        Locate,
        TextQuote,
        Sparkles,
        SpellCheck,
        HatGlasses,
        RotateCcwClock,
        Archive,
        SearchX,
        Music,
        CircleDashed,
        CircleMinus,
        ArrowDownLeft,
        ArrowUpRight,
        // Session device pictures and the session box (`ui::security::session_list`).
        Smartphone,
        Tablet,
        Laptop,
        AppWindow,
        // Inline keyboard buy buttons (`ui::message_payments::corner_icon`).
        CreditCard,
        MessageCirclePlus,
        // The story editor's tools.
        Shapes,
        Highlighter,
        Droplet,
        MoveUpRight,
        Type,
        Pen,
        Brush,
        TextAlignStart,
        TextAlignCenter,
        TextAlignEnd,
        Circle,
        RectangleHorizontal,
        // Message filters: the header menu and "filter like this".
        ListFilter,
        // The reply bar's options menu (`ui::reply_options_ui`).
        TextQuote,
        Locate,
        // Live story comments hidden (`ui::story_viewer::live_composer`).
        MessageSquareOff
    ]
);

#[cfg(target_arch = "wasm32")]
gpui_kit::assets::icon_assets!(
    WasmKitIcons,
    [
        ALargeSmall,
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        ArrowUp,
        Asterisk,
        Ban,
        Battery,
        BatteryCharging,
        BatteryFull,
        BatteryLow,
        BatteryMedium,
        BatteryWarning,
        Bell,
        BookOpen,
        Bot,
        Building2,
        Calendar,
        CaseSensitive,
        ChartPie,
        Check,
        ChevronDown,
        ChevronLeft,
        ChevronRight,
        ChevronUp,
        ChevronsUpDown,
        CircleAlert,
        CircleCheck,
        CircleUser,
        CircleX,
        Close,
        Copy,
        Cpu,
        Dash,
        Delete,
        Ellipsis,
        EllipsisVertical,
        ExternalLink,
        Eye,
        EyeOff,
        File,
        FileText,
        Folder,
        FolderClosed,
        FolderOpen,
        Frame,
        GalleryVerticalEnd,
        Github,
        Globe,
        HardDrive,
        Heart,
        HeartOff,
        Inbox,
        Info,
        Inspector,
        LayoutDashboard,
        Loader,
        LoaderCircle,
        Map,
        Maximize,
        MemoryStick,
        Menu,
        Mic,
        Minimize,
        Minus,
        Moon,
        Network,
        Palette,
        PanelBottom,
        PanelBottomOpen,
        PanelLeft,
        PanelLeftClose,
        PanelLeftOpen,
        PanelRight,
        PanelRightClose,
        PanelRightOpen,
        Pause,
        Play,
        Plus,
        Redo,
        Redo2,
        RefreshCw,
        Replace,
        ResizeCorner,
        RotateCw,
        Search,
        Settings,
        Settings2,
        SortAscending,
        SortDescending,
        Square,
        SquareTerminal,
        Star,
        StarFill,
        StarOff,
        Sun,
        ThumbsDown,
        ThumbsUp,
        TriangleAlert,
        Undo,
        Undo2,
        User,
        WholeWord,
        WindowClose,
        WindowMaximize,
        WindowMinimize,
        WindowRestore,
    ]
);

#[derive(Clone, Copy, Default)]
pub(crate) struct OxiAssets;

/// An outlined icon under another path, which stays outlined while the app's
/// icons are the filled ones (`ui::style_look::row_icon`).
pub(crate) const OUTLINED: &str = "icons/outlined/";

impl gpui_kit::gpui::AssetSource for OxiAssets {
    fn load(&self, path: &str) -> gpui_kit::gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        // The default bundle errors on unknown paths; fall through to the
        // scoped icons instead of propagating.
        if let Some(png) = oxi::app_icon::asset(path) {
            return Ok(Some(std::borrow::Cow::Borrowed(png)));
        }
        if let Some(icon) = path.strip_prefix(OUTLINED) {
            return self.load(&format!("icons/{icon}"));
        }
        if let Some(filled) = oxi::filled_icons::load(path) {
            return Ok(Some(std::borrow::Cow::Owned(filled)));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            match gpui_kit::assets::Assets.load(path) {
                Ok(Some(data)) => Ok(Some(data)),
                _ => OxiIcons.load(path),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            match WasmKitIcons.load(path) {
                Ok(Some(data)) => Ok(Some(data)),
                _ => OxiIcons.load(path),
            }
        }
    }

    fn list(&self, path: &str) -> gpui_kit::gpui::Result<Vec<gpui_kit::gpui::SharedString>> {
        #[cfg(not(target_arch = "wasm32"))]
        let mut out = gpui_kit::assets::Assets.list(path)?;
        #[cfg(target_arch = "wasm32")]
        let mut out = WasmKitIcons.list(path)?;
        out.extend(OxiIcons.list(path)?);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::OxiAssets;
    use gpui_kit::assets::IconName;
    use gpui_kit::gpui::AssetSource as _;
    use std::borrow::Cow;
    use std::collections::{BTreeSet, HashMap};
    use std::path::Path;

    /// How the UI spells `gpui_kit::assets::IconName`, aliases included.
    const SPELLINGS: [&str; 3] = ["IconName::", "Lucide::", "I::"];

    /// Every `<spelling><Variant>` named in a `.rs` file under `dir`.
    fn named_icons(dir: &Path, found: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                named_icons(&path, found);
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            for line in std::fs::read_to_string(&path).unwrap().lines() {
                let code = line.split("//").next().unwrap_or_default();
                for spelling in SPELLINGS {
                    for (at, _) in code.match_indices(spelling) {
                        let (head, tail) = code.split_at(at);
                        let before = head.chars().next_back();
                        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                            continue;
                        }
                        let name = tail
                            .chars()
                            .skip(spelling.len())
                            .take_while(char::is_ascii_alphanumeric)
                            .collect();
                        found.insert(name);
                    }
                }
            }
        }
    }

    /// An icon missing from the bundle draws as an empty space, with no error.
    #[test]
    fn every_icon_the_ui_names_is_bundled() {
        let icons: HashMap<String, IconName> = IconName::ALL
            .iter()
            .map(|&icon| (format!("{icon:?}"), icon))
            .collect();
        let mut named = BTreeSet::new();
        named_icons(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut named,
        );
        assert!(named.contains("Reply"), "the scan found no icons");
        let missing: Vec<&String> = named
            .iter()
            .filter(|name| {
                icons
                    .get(*name)
                    .is_some_and(|icon| !matches!(OxiAssets.load(&icon.path()), Ok(Some(_))))
            })
            .collect();
        assert!(missing.is_empty(), "add these to OxiIcons: {missing:?}");
    }

    /// An icon read from disk exists only on the machine that built the app,
    /// so a published debug build (Canary) would draw nothing for it.
    #[test]
    fn every_bundled_icon_is_embedded_in_the_binary() {
        let paths = OxiAssets.list("icons/").unwrap();
        assert!(!paths.is_empty());
        for path in paths {
            assert!(
                matches!(OxiAssets.load(&path), Ok(Some(Cow::Borrowed(_)))),
                "{path} is read from disk"
            );
        }
    }
}
