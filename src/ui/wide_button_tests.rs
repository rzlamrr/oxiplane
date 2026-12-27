//! The room the icon buttons take the pointer in, in a laid-out window.

use crate::ui::app::OxiApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::OxiShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AppContext as _, Bounds, Entity, Modifiers, Pixels, Point, TestAppContext, VisualTestContext,
    point, px, size,
};
use oxi::density::Density;
use oxi::layout_style::LayoutStyle;

struct Ui {
    app: Entity<OxiApp>,
    cx: VisualTestContext,
}

impl Ui {
    fn open(cx: &mut TestAppContext, density: Density, layout: LayoutStyle) -> Self {
        oxi::settings::use_isolated_app_root(oxi::scratch::process_dir("oxi-wide-button"));
        cx.update(gpui_kit::init);
        crate::ui::interface_zoom::set_initial_zoom(1.);
        let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let slot_in = slot.clone();
        let handle = cx.open_window(size(px(1200.), px(860.)), move |window, cx| {
            let demo = ScreenshotDemo::named("ready-kept-messages");
            let view = cx.new(|cx| OxiApp::new_with_demo(window, cx, None, Some(demo)));
            *slot_in.borrow_mut() = Some(view.clone());
            let shell = cx.new(|_| OxiShell::new(view));
            Root::new(shell, window, cx)
        });
        let app = slot.borrow().clone().expect("app view");
        let mut ui = Self {
            app,
            cx: VisualTestContext::from_window(handle.into(), cx),
        };
        ui.cx.update(|_, cx| cx.set_reduce_motion(true));
        let app = ui.app.clone();
        app.update(&mut ui.cx, |app, cx| {
            app.set_appearance(cx, |appearance| {
                appearance.density = density;
                appearance.layout = layout;
            });
        });
        ui.draw();
        ui
    }

    fn draw(&mut self) {
        self.cx.run_until_parked();
        for _ in 0..3 {
            self.cx.update(|window, cx| window.render_frame(cx));
        }
    }

    fn bounds(&mut self, id: &'static str) -> Bounds<Pixels> {
        self.cx.update(|window, _| {
            let target = window.find(id);
            assert!(target.visible(), "{id} is not on screen");
            target.bounds()
        })
    }

    fn click_at(&mut self, at: Point<Pixels>) {
        self.cx.simulate_click(at, Modifiers::default());
        self.draw();
    }
}

fn all() -> impl Iterator<Item = (Density, LayoutStyle)> {
    [Density::Standard, Density::Compact]
        .into_iter()
        .flat_map(|density| {
            [LayoutStyle::Classic, LayoutStyle::Floating].map(|layout| (density, layout))
        })
}

/// Each button starts where the one before it ends.
fn assert_side_by_side(ui: &mut Ui, row: &[&'static str], of: &str) {
    for pair in row.windows(2) {
        let (before, after) = (ui.bounds(pair[0]), ui.bounds(pair[1]));
        assert_eq!(before.right(), after.left(), "{pair:?} {of}");
    }
}

#[gpui_kit::test]
fn a_bars_buttons_stand_side_by_side(cx: &mut TestAppContext) {
    for (density, layout) in all() {
        let ui = &mut Ui::open(cx, density, layout);
        let of = format!("{density:?} {layout:?}");
        let header = [
            "conversation-identity",
            "chat-find",
            "chat-info-toggle",
            "chat-more-menu",
        ];
        assert_side_by_side(ui, &header, &of);
        let name = ui.bounds("conversation-identity");
        for id in header {
            let button = ui.bounds(id);
            assert_eq!(button.top(), name.top(), "{id} {of}");
            assert_eq!(button.bottom(), name.bottom(), "{id} {of}");
        }
        assert_side_by_side(
            ui,
            &["composer-attach", "composer-emoji", "composer-format-menu"],
            &of,
        );
    }
}

#[gpui_kit::test]
fn a_click_far_from_the_icon_still_counts(cx: &mut TestAppContext) {
    let ui = &mut Ui::open(cx, Density::Standard, LayoutStyle::Classic);
    // The outer buttons end at the pane's edge.
    let (mic, more) = (ui.bounds("record-mode-wrap"), ui.bounds("chat-more-menu"));
    assert_eq!(mic.right(), more.right());

    let find = ui.bounds("chat-find");
    ui.click_at(find.origin + point(px(2.), px(2.)));
    let open = |ui: &mut Ui| {
        let app = ui.app.clone();
        app.read_with(&ui.cx, |app, _| app.chat_search_is_open())
    };
    assert!(open(ui), "the search button's corner opens the search");
}
