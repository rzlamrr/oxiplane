//! Row building blocks of settings pages: a titled group and a row that
//! opens something, with its current value on the right.
#![deny(clippy::indexing_slicing)]

use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::group_box::{GroupBox, GroupBoxVariants};
use gpui_kit::component::radio::Radio;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// A one-line row. In rems, so it grows with the Settings text.
const ROW_HEIGHT: Rems = Rems(3.);

/// A titled group of rows on an outlined surface (the fill is too close to
/// the page in dark themes).
pub(in crate::ui) fn group(
    title: Option<&'static str>,
    rows: impl IntoIterator<Item = AnyElement>,
) -> GroupBox {
    GroupBox::new()
        .outline()
        .content_style(StyleRefinement::default().p_2().gap_0())
        .when_some(title, |this, title| this.title(title))
        .children(rows)
}

/// The heading of a few rows inside a group or a popup.
pub(in crate::ui) fn heading(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .px_3()
        .pt_2()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// A line that explains the rows above it, or stands in for rows that are
/// not there.
pub(in crate::ui) fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .px_3()
        .py_2()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// One choice of several, with an optional line under it. `mark` stands
/// after the title (a lock on a choice that needs Premium).
pub(in crate::ui) fn radio_row(
    id: impl Into<ElementId>,
    title: &'static str,
    caption: Option<SharedString>,
    mark: Option<IconName>,
    selected: bool,
    on_pick: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Radio {
    let muted = cx.theme().muted_foreground;
    Radio::new(id)
        .checked(selected)
        .accessibility_label(title)
        .w_full()
        .px_3()
        .py_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(title)
                .when_some(mark, |this, mark| {
                    this.child(Icon::new(mark).size_3().text_color(muted))
                }),
        )
        .when_some(caption, |this, caption| {
            this.child(div().text_xs().text_color(muted).child(caption))
        })
        .on_click(on_pick)
}

/// A title and caption with a control of its own on the right: a set of
/// choices, say.
pub(in crate::ui) fn choice_row(
    title: &'static str,
    caption: Option<&'static str>,
    control: impl IntoElement,
    cx: &App,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_3()
        .w_full()
        .min_h(ROW_HEIGHT)
        .px_3()
        .py_3()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(div().text_sm().child(title))
                .when_some(caption, |this, caption| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(caption),
                    )
                }),
        )
        .child(control)
        .into_any_element()
}

/// A row that opens a screen or a page: title, current value, chevron. A
/// kit button, for its hover fill, focus ring and keyboard press.
pub(in crate::ui) fn link_row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    value: Option<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let title: SharedString = title.into();
    Button::new(id)
        .ghost()
        .w_full()
        .px_3()
        .h(ROW_HEIGHT)
        .accessibility_label(title.clone())
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .w_full()
                .child(div().flex_1().min_w_0().text_sm().truncate().child(title))
                .when_some(value, |this, value| {
                    this.child(
                        div()
                            .flex_shrink(1.)
                            .min_w_0()
                            .max_w(relative(0.6))
                            .truncate()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(value),
                    )
                })
                .child(
                    Icon::new(IconName::ChevronRight)
                        .size_4()
                        .text_color(cx.theme().muted_foreground),
                ),
        )
        .on_click(on_click)
        .into_any_element()
}

/// A link row with a second line under the title: what the row opens is
/// set to now (an auto-download network's caps, an export in progress).
pub(in crate::ui) fn detail_row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    caption: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Button {
    let title: SharedString = title.into();
    Button::new(id)
        .ghost()
        .w_full()
        .px_3()
        .h_auto()
        .accessibility_label(title.clone())
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .w_full()
                .py_2p5()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().truncate().child(title))
                        .child(
                            div()
                                .text_xs()
                                .truncate()
                                .text_color(cx.theme().muted_foreground)
                                .child(caption.into()),
                        ),
                )
                .child(
                    Icon::new(IconName::ChevronRight)
                        .size_4()
                        .text_color(cx.theme().muted_foreground),
                ),
        )
        .on_click(on_click)
}

/// A row with a leading icon that acts or opens something: a chevron for a
/// screen inside Oxiplane, an external-link mark for a browser page, a copy
/// mark when it copies.
pub(in crate::ui) fn icon_row(
    id: impl Into<ElementId>,
    icon: IconName,
    title: &'static str,
    trailing: IconName,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    Button::new(id)
        .ghost()
        .w_full()
        .px_3()
        .h(ROW_HEIGHT)
        .accessibility_label(title)
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .w_full()
                .child(Icon::new(icon).size_4().text_color(muted))
                .child(div().flex_1().min_w_0().text_sm().truncate().child(title))
                .child(Icon::new(trailing).size_4().text_color(muted)),
        )
        .on_click(on_click)
        .into_any_element()
}

/// A row that acts at once (Log out): icon and title in the danger color,
/// no chevron.
pub(in crate::ui) fn danger_row(
    id: impl Into<ElementId>,
    icon: IconName,
    title: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    Button::new(id)
        .ghost()
        .w_full()
        .px_3()
        .h(ROW_HEIGHT)
        .accessibility_label(title)
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .w_full()
                .text_sm()
                .text_color(cx.theme().danger)
                .child(Icon::new(icon).size_4())
                .child(title),
        )
        .on_click(on_click)
        .into_any_element()
}

/// A row with a switch on the right, and an optional line under the title.
pub(in crate::ui) fn switch_row(
    id: impl Into<ElementId>,
    title: &'static str,
    caption: Option<&'static str>,
    checked: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let switch = gpui_kit::component::switch::Switch::new(id)
        .checked(checked)
        .accessibility_label(title)
        .on_click(on_change);
    choice_row(title, caption, switch, cx)
}
