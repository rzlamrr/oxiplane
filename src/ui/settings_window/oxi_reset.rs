//! "Reset Oxi settings", under every part of the Oxi page: each option goes
//! back to what a new Oxiplane starts with. What the user wrote or collected
//! stays: filters, hidden senders and messages, and kept messages.
#![deny(clippy::indexing_slicing)]

use super::OxiApp;
use super::rows::{danger_row, group};
use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::*;
use oxi::lang::{keys, tr};
use oxi::oxi::OxiPrefs;
use oxi::oxi::display::DisplayPrefs;
use oxi::oxi::look::LookOptions;
use oxi::oxi::options::SmallOptions;
use oxi::oxi::sending::SendingPrefs;
use oxi::oxi::tools::ToolPrefs;

impl OxiApp {
    pub(super) fn oxi_reset_group(&self, cx: &mut Context<Self>) -> GroupBox {
        let row = danger_row(
            "oxi.reset",
            IconName::RotateCcw,
            tr(keys::Q_OXI_RESET),
            cx.listener(|this, _, window, cx| this.ask_reset_oxi(window, cx)),
            cx,
        );
        group(None, [self.setting_spot(&["oxi.reset"], row, cx)])
    }

    fn ask_reset_oxi(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let app = app.clone();
            alert
                .description(tr(keys::Q_OXI_RESET_ASK))
                .ok_text(tr(keys::Q_PREFS_RESET))
                .cancel_text(tr(keys::CANCEL))
                .show_cancel(true)
                .on_ok(move |_, _, cx| {
                    let _ = app.update(cx, |this, cx| this.reset_oxi(cx));
                    true
                })
        });
    }

    /// Through each option's own funnel, so that everything a switch does
    /// by hand happens here too.
    fn reset_oxi(&mut self, cx: &mut Context<Self>) {
        // For every account, not only the one on screen.
        self.set_separate_ghost(false, cx);
        self.set_oxi_prefs(cx, |prefs| *prefs = OxiPrefs::default());
        self.set_sending_prefs(cx, |prefs| *prefs = SendingPrefs::default());
        self.set_tool_prefs(cx, |prefs| *prefs = ToolPrefs::default());
        self.set_display_prefs(cx, |prefs| *prefs = DisplayPrefs::default());
        self.set_oxi_options(cx, |options| *options = SmallOptions::default());
        self.set_look(cx, |look| *look = LookOptions::default());
        // The fields hold their own text; the next frame makes them anew.
        self.preferences.look = None;
    }
}

#[cfg(test)]
mod tests {
    use crate::ui::app::OxiApp;
    use crate::ui::task_rig_tests::{demo_app, frames};
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
    use oxi::ids::AccountKey;
    use oxi::oxi::display::{self, ChannelButton, DisplayPrefs};
    use oxi::oxi::ghost::{self, GhostScope};
    use oxi::oxi::look::{self, LookOptions};
    use oxi::oxi::options::{self, SmallOptions};
    use oxi::oxi::sending::{self, SendingPrefs, WithoutSound};
    use oxi::oxi::tools::{self, ToolPrefs};
    use oxi::oxi::{OxiPrefs, prefs, shared_prefs};
    use oxi::settings_catalog::Page;

    fn page(cx: &mut TestAppContext) -> (Entity<OxiApp>, VisualTestContext) {
        let root = oxi::scratch::process_dir("oxi-oxi-reset-ui");
        let _ = std::fs::create_dir_all(&root);
        oxi::settings::use_isolated_app_root(root);
        let (app, mut vcx) = demo_app(cx);
        vcx.simulate_resize(size(px(1200.), px(3200.)));
        app.update(&mut vcx, |app, cx| {
            app.open_settings_at(Page::Oxi, "oxi.reset", cx);
            app.set_separate_ghost(true, cx);
            app.set_oxi_prefs(cx, |prefs| {
                prefs.ghost = true;
                prefs.keep_edits = false;
            });
            app.set_sending_prefs(cx, |prefs| prefs.without_sound = WithoutSound::Always);
            app.set_tool_prefs(cx, |prefs| prefs.shot_date = true);
            app.set_display_prefs(cx, |prefs| prefs.channel_bar = ChannelButton::Hidden);
            app.set_oxi_options(cx, |options| options.show_message_seconds = true);
            app.set_look(cx, |look| look.edited_mark = "changed".to_string());
            cx.notify();
        });
        frames(&mut vcx);
        (app, vcx)
    }

    fn click(vcx: &mut VisualTestContext, id: &'static str) {
        vcx.update(|window, cx| window.click(id, cx));
        frames(vcx);
    }

    fn mark_shown(app: &Entity<OxiApp>, vcx: &mut VisualTestContext) -> Option<String> {
        app.read_with(vcx, |app, cx| {
            let look = app.preferences.look.as_ref()?;
            Some(look.edited_mark.read(cx).value().to_string())
        })
    }

    #[gpui_kit::test]
    fn everything_goes_back_after_a_question(cx: &mut TestAppContext) {
        let (app, mut vcx) = page(cx);
        let vcx = &mut vcx;
        assert_eq!(mark_shown(&app, vcx).as_deref(), Some("changed"));

        click(vcx, "oxi.reset");
        click(vcx, "cancel");
        assert!(
            prefs(&AccountKey::primary()).ghost,
            "a refusal changes nothing"
        );

        click(vcx, "oxi.reset");
        click(vcx, "ok");
        let paths = OxiApp::appearance_paths();
        assert_eq!(shared_prefs(), OxiPrefs::default());
        assert_eq!(ghost::current(), GhostScope::Shared);
        assert_eq!(ghost::load(&paths), GhostScope::Shared);
        assert_eq!(oxi::oxi::prefs::load(&paths), OxiPrefs::default());
        assert_eq!(sending::current(), SendingPrefs::default());
        assert_eq!(sending::load(&paths), SendingPrefs::default());
        assert_eq!(tools::prefs(), ToolPrefs::default());
        assert_eq!(tools::load(&paths), ToolPrefs::default());
        assert_eq!(display::current(), DisplayPrefs::default());
        assert_eq!(display::load(&paths), DisplayPrefs::default());
        assert_eq!(options::current(), SmallOptions::default());
        assert_eq!(options::load(&paths), SmallOptions::default());
        assert_eq!(*look::current(), LookOptions::default());
        assert_eq!(look::load(&paths), LookOptions::default());
        // The field shows it too.
        assert_eq!(mark_shown(&app, vcx).as_deref(), Some(""));
    }
}
