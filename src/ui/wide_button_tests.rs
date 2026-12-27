//! The room the icon buttons take the pointer in, in a laid-out window.

use crate::ui::app::OxiApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::OxiShell;
use crate::ui::wide_button::WideButton as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::Root;
use gpui_kit::component::button::Button;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, IntoElement, Modifiers, ParentElement as _, Pixels,
    Point, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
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

/// Two rows alike but for the room their button takes.
struct TwoRows {
    pressed: usize,
}

impl Render for TwoRows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str| Button::new(id).icon(IconName::X);
        let row = |id: &'static str, button: Button| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_2()
                .child(button)
                .child(Button::new(id).label("next"))
        };
        div()
            .size_full()
            .child(row("next-plain", button("plain")))
            .child(row(
                "next-roomy",
                button("roomy")
                    .room(32., [8., 4., 8., 12.])
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pressed += 1;
                        cx.notify();
                    })),
            ))
    }
}

#[gpui_kit::test]
fn a_button_takes_its_room_and_moves_nothing(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(400.), px(200.)), move |window, cx| {
        let view = cx.new(|_| TwoRows { pressed: 0 });
        *slot_in.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    let view = slot.borrow().clone().expect("the rows");
    let mut cx = VisualTestContext::from_window(handle.into(), cx);
    cx.run_until_parked();
    let mut bounds = |id: &'static str| {
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.find(id).bounds()
        })
    };
    let (plain, roomy) = (bounds("plain"), bounds("roomy"));
    let (next_plain, next_roomy) = (bounds("next-plain"), bounds("next-roomy"));
    assert_eq!(plain.size, size(px(32.), px(32.)));
    assert_eq!(roomy.size, size(px(48.), px(48.)));
    assert_eq!(next_plain.left(), next_roomy.left(), "the neighbour stays");
    assert_eq!(roomy.left(), px(0.), "out to the edge");
    assert_eq!(roomy.right() + px(4.), next_roomy.left(), "half the gap");
    // The rows are as tall as before: the second starts where the first ends.
    assert_eq!(roomy.top(), px(48.));

    cx.simulate_click(roomy.origin + point(px(1.), px(1.)), Modifiers::default());
    view.read_with(&cx, |view, _| assert_eq!(view.pressed, 1));
}
