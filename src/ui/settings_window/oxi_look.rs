//! The Oxi page's look options: corners, the font of code, marks, and
//! which buttons show. The options are `oxi::oxi::look`.
#![deny(clippy::indexing_slicing)]

use super::OxiApp;
use super::rows::{choice_row, group, switch_row};
use crate::ui::capture_block::CAPTURE_BLOCK_SUPPORTED;
use crate::ui::oxi_look::{LookControls, bubble_radius};
use gpui_kit::component::button::*;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::Select;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use oxi::lang::{Key, keys, tr};
use oxi::oxi::look::{
    AVATAR_CORNERS_MAX, BUBBLE_RADIUS_MAX, ComposerButton, HIDEABLE_MENU_ENTRIES, LookOptions,
    MarkStyle, MenuVisibility, current,
};

fn composer_button_name(button: ComposerButton) -> Key {
    match button {
        ComposerButton::Attach => keys::Q_OXI_LOOK_ATTACH,
        ComposerButton::Emoji => keys::Q_OXI_LOOK_EMOJI,
        ComposerButton::Formatting => keys::Q_OXI_LOOK_FORMATTING,
        ComposerButton::Commands => keys::BOT_COMMANDS_START,
        ComposerButton::Microphone => keys::Q_OXI_LOOK_MICROPHONE,
        ComposerButton::AiEditor => keys::AI_COMPOSE_TITLE,
    }
}

fn visibility_name(visibility: MenuVisibility) -> Key {
    match visibility {
        MenuVisibility::Visible => keys::Q_OXI_LOOK_ALWAYS,
        MenuVisibility::Hidden => keys::LOCAL_STORAGE_LIMIT_NEVER,
        MenuVisibility::WithModifier if cfg!(target_os = "macos") => keys::Q_OXI_LOOK_WITH_KEY_MAC,
        MenuVisibility::WithModifier => keys::Q_OXI_LOOK_WITH_KEY,
    }
}

/// The bubble radius in effect: the chosen one, or the theme's.
fn shown_radius(options: &LookOptions, cx: &App) -> u8 {
    options
        .bubble_radius
        .unwrap_or_else(|| f32::from(bubble_radius(cx)).round() as u8)
        .min(BUBBLE_RADIUS_MAX)
}

/// A setting on the page: its name and a value on one line, the control and
/// a hint under them.
fn block(
    title: Key,
    value: Option<SharedString>,
    about: Option<Key>,
    control: AnyElement,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    div()
        .flex()
        .flex_col()
        .gap_1p5()
        .px_3()
        .py_2()
        .child(
            div()
                .flex()
                .justify_between()
                .text_sm()
                .child(tr(title))
                .children(value.map(|value| div().text_color(muted).child(value))),
        )
        .child(control)
        .children(about.map(|about| div().text_xs().text_color(muted).child(tr(about))))
        .into_any_element()
}

impl OxiApp {
    /// Build the page's controls, and a slider again when its value changed
    /// elsewhere ("Default"). Called as the page renders.
    pub(super) fn ensure_look_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = current();
        let radius = shown_radius(&options, cx);
        let corners = options.avatar_corners;
        match self.preferences.look.take() {
            None => {
                self.preferences.look = Some(LookControls {
                    mono_font: Self::new_family_picker(
                        &options.mono_font,
                        |this, family, cx| this.set_look(cx, |look| look.mono_font = family),
                        window,
                        cx,
                    ),
                    edited_mark: Self::mark_field(
                        &options.edited_mark,
                        keys::Q_MEDIA_EDITED,
                        |look, text| look.edited_mark = text,
                        window,
                        cx,
                    ),
                    deleted_mark: Self::mark_field(
                        &options.deleted_mark,
                        keys::Q_OXI_DELETED,
                        |look, text| look.deleted_mark = text,
                        window,
                        cx,
                    ),
                    bubble_radius: (radius, Self::radius_slider(radius, cx)),
                    avatar_corners: (corners, Self::corners_slider(corners, cx)),
                });
            }
            Some(mut controls) => {
                if controls.bubble_radius.0 != radius {
                    controls.bubble_radius = (radius, Self::radius_slider(radius, cx));
                }
                if controls.avatar_corners.0 != corners {
                    controls.avatar_corners = (corners, Self::corners_slider(corners, cx));
                }
                self.preferences.look = Some(controls);
            }
        }
    }

    /// A field whose text is kept as it is typed.
    fn mark_field(
        stored: &str,
        placeholder: Key,
        save: fn(&mut LookOptions, String),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let stored = stored.to_string();
        let field = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr(placeholder))
                .default_value(stored)
        });
        cx.subscribe(&field, move |this, field, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let text = field.read(cx).value().to_string();
                this.set_look(cx, |look| save(look, text));
            }
        })
        .detach();
        field
    }

    fn radius_slider(value: u8, cx: &mut Context<Self>) -> Entity<SliderState> {
        Self::look_slider(value, BUBBLE_RADIUS_MAX, cx, |this, value, cx| {
            if let Some(controls) = this.preferences.look.as_mut() {
                controls.bubble_radius.0 = value;
            }
            // Letting go where the theme's own radius is keeps it the theme's.
            if shown_radius(&current(), cx) != value {
                this.set_look(cx, |look| look.bubble_radius = Some(value));
            }
        })
    }

    fn corners_slider(value: u8, cx: &mut Context<Self>) -> Entity<SliderState> {
        Self::look_slider(value, AVATAR_CORNERS_MAX, cx, |this, value, cx| {
            if let Some(controls) = this.preferences.look.as_mut() {
                controls.avatar_corners.0 = value;
            }
            this.set_look(cx, |look| look.avatar_corners = value);
        })
    }

    fn look_slider(
        value: u8,
        max: u8,
        cx: &mut Context<Self>,
        save: fn(&mut Self, u8, &mut Context<Self>),
    ) -> Entity<SliderState> {
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(f32::from(max))
                .step(1.)
                .default_value(f32::from(value))
        });
        cx.subscribe(&slider, move |this, _, event: &SliderEvent, cx| {
            let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
            save(this, value.end().round() as u8, cx);
        })
        .detach();
        slider
    }

    pub(super) fn oxi_look_groups(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let options = current();
        vec![
            group(
                Some(tr(keys::Q_OXI_LOOK_SEC_MESSAGES)),
                self.look_message_rows(&options, cx),
            )
            .into_any_element(),
            group(
                Some(tr(keys::Q_OXI_LOOK_SEC_MENU)),
                [self.look_menu_tiles(&options, cx)],
            )
            .into_any_element(),
            group(
                Some(tr(keys::Q_OXI_LOOK_SEC_TRAY)),
                [self.look_tray_rows(&options, cx)],
            )
            .into_any_element(),
            group(
                Some(tr(keys::Q_OXI_LOOK_SEC_COMPOSER)),
                [self.look_composer_buttons(&options, cx)],
            )
            .into_any_element(),
        ]
    }

    pub(super) fn oxi_message_menu_group(&self, cx: &mut Context<Self>) -> GroupBox {
        group(
            Some(tr(keys::Q_OXI_LOOK_SEC_MESSAGE_MENU)),
            self.message_menu_rows(&current(), cx),
        )
    }

    fn look_message_rows(&self, options: &LookOptions, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(controls) = self.preferences.look.as_ref() else {
            return Vec::new();
        };
        let slider = |state: &Entity<SliderState>, label: Key, cx: &App| {
            div().flex_1().min_w_0().child(
                Slider::new(state)
                    .bg(cx.theme().primary)
                    .accessibility_label(tr(label)),
            )
        };
        let radius = div()
            .flex()
            .items_center()
            .gap_3()
            .child(slider(
                &controls.bubble_radius.1,
                keys::Q_OXI_LOOK_BUBBLE_RADIUS,
                cx,
            ))
            .child(self.appearance_chip(
                "oxi-bubble-radius-default",
                tr(keys::SETTINGS_CALL_DEVICE_DEFAULT),
                options.bubble_radius.is_none(),
                cx,
                |this, cx| this.set_look(cx, |look| look.bubble_radius = None),
            ));
        let corners = match options.avatar_corners {
            0 => tr(keys::Q_OXI_LOOK_SQUARE).to_string(),
            AVATAR_CORNERS_MAX => tr(keys::Q_OXI_LOOK_ROUND).to_string(),
            some => format!("{}%", u32::from(some) * 100 / u32::from(AVATAR_CORNERS_MAX)),
        };
        let icons = options.mark_style == MarkStyle::Icon;
        let mut rows = vec![
            self.setting_spot(
                &["oxi.bubble_radius"],
                block(
                    keys::Q_OXI_LOOK_BUBBLE_RADIUS,
                    Some(format!("{} px", shown_radius(options, cx)).into()),
                    None,
                    radius.into_any_element(),
                    cx,
                ),
                cx,
            ),
            self.setting_spot(
                &["oxi.remove_tail"],
                switch_row(
                    "oxi.remove_tail",
                    tr(keys::Q_OXI_LOOK_REMOVE_TAIL),
                    Some(tr(keys::Q_OXI_LOOK_REMOVE_TAIL_ABOUT)),
                    options.remove_bubble_tail,
                    cx.listener(|this, &on: &bool, _, cx| {
                        this.set_look(cx, |look| look.remove_bubble_tail = on);
                    }),
                    cx,
                ),
                cx,
            ),
            self.setting_spot(
                &["oxi.avatar_corners"],
                block(
                    keys::Q_OXI_LOOK_AVATAR_CORNERS,
                    Some(corners.into()),
                    Some(keys::Q_OXI_LOOK_AVATAR_CORNERS_ABOUT),
                    slider(
                        &controls.avatar_corners.1,
                        keys::Q_OXI_LOOK_AVATAR_CORNERS,
                        cx,
                    )
                    .into_any_element(),
                    cx,
                ),
                cx,
            ),
            self.setting_spot(
                &["oxi.same_forum_corners"],
                switch_row(
                    "oxi.same_forum_corners",
                    tr(keys::Q_OXI_LOOK_FORUM_CORNERS),
                    Some(tr(keys::Q_OXI_LOOK_FORUM_CORNERS_ABOUT)),
                    options.same_forum_corners,
                    cx.listener(|this, &on: &bool, _, cx| {
                        this.set_look(cx, |look| look.same_forum_corners = on);
                    }),
                    cx,
                ),
                cx,
            ),
            self.setting_spot(
                &["oxi.mono_font"],
                block(
                    keys::Q_OXI_LOOK_MONO_FONT,
                    None,
                    Some(keys::Q_OXI_LOOK_MONO_FONT_ABOUT),
                    Select::new(&controls.mono_font)
                        .search_placeholder(tr(keys::Q_MISC_SEARCH_FONTS))
                        .accessibility_label(tr(keys::Q_OXI_LOOK_MONO_FONT))
                        .menu_max_h(px(280.))
                        .w(px(260.))
                        .into_any_element(),
                    cx,
                ),
                cx,
            ),
            self.setting_spot(
                &["oxi.mark_icons"],
                switch_row(
                    "oxi.mark_icons",
                    tr(keys::Q_OXI_LOOK_MARK_ICONS),
                    Some(tr(keys::Q_OXI_LOOK_MARK_ICONS_ABOUT)),
                    icons,
                    cx.listener(|this, &on: &bool, _, cx| {
                        this.set_look(cx, |look| {
                            look.mark_style = if on { MarkStyle::Icon } else { MarkStyle::Text };
                        });
                    }),
                    cx,
                ),
                cx,
            ),
        ];
        let marks: [(&'static [&'static str], Key, &Entity<InputState>); 2] = [
            (
                &["oxi.edited_mark"],
                keys::Q_OXI_LOOK_EDITED_MARK,
                &controls.edited_mark,
            ),
            (
                &["oxi.deleted_mark"],
                keys::Q_OXI_LOOK_DELETED_MARK,
                &controls.deleted_mark,
            ),
        ];
        for (ids, title, field) in marks {
            // With icons the words are not shown: dimmed, not gone, so
            // search still lands on them.
            let row = block(
                title,
                None,
                Some(keys::Q_OXI_LOOK_MARK_ABOUT),
                Input::new(field)
                    .disabled(icons)
                    .w(px(260.))
                    .into_any_element(),
                cx,
            );
            let row = div().when(icons, |this| this.opacity(0.5)).child(row);
            rows.push(self.setting_spot(ids, row, cx));
        }
        rows
    }

    /// Checked while the button shows.
    fn look_checkbox(
        &self,
        id: (&'static str, usize),
        label: &'static str,
        shown: bool,
        save: impl Fn(&mut LookOptions, bool) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .w(relative(0.5))
            .py_1()
            .pr_2()
            .child(
                Checkbox::new(id)
                    .label(label)
                    .checked(shown)
                    .on_click(cx.listener(move |this, &on: &bool, _, cx| {
                        this.set_look(cx, |look| save(look, on));
                    })),
            )
            .into_any_element()
    }

    fn look_menu_tiles(&self, options: &LookOptions, cx: &mut Context<Self>) -> AnyElement {
        let mut boxes: Vec<AnyElement> = HIDEABLE_MENU_ENTRIES
            .into_iter()
            .enumerate()
            .map(|(at, entry)| {
                self.look_checkbox(
                    ("oxi-menu-tile", at),
                    self.main_menu_label(entry),
                    options.shows_entry(entry),
                    move |look, on| look.show_entry(entry, on),
                    cx,
                )
            })
            .collect();
        boxes.push(self.look_checkbox(
            ("oxi-menu-switch", 0),
            tr(keys::MENU_NIGHT_MODE),
            options.shows_night_mode(),
            |look, on| look.hide_night_mode = !on,
            cx,
        ));
        boxes.push(self.look_checkbox(
            ("oxi-menu-switch", 1),
            tr(keys::Q_OXI_GHOST),
            options.shows_ghost_mode(),
            |look, on| look.hide_ghost_mode = !on,
            cx,
        ));
        if CAPTURE_BLOCK_SUPPORTED {
            boxes.push(self.look_checkbox(
                ("oxi-menu-switch", 2),
                tr(keys::Q_OXI_STREAMER_MODE),
                options.show_streamer_mode,
                |look, on| look.show_streamer_mode = on,
                cx,
            ));
        }
        self.setting_spot(
            &["oxi.menu_tiles"],
            div().flex().flex_wrap().px_3().py_2().children(boxes),
            cx,
        )
    }

    fn look_tray_rows(&self, options: &LookOptions, cx: &mut Context<Self>) -> AnyElement {
        let mut boxes = vec![self.look_checkbox(
            ("oxi-tray-switch", 0),
            tr(keys::Q_OXI_GHOST),
            !options.hide_tray_ghost,
            |look, on| look.hide_tray_ghost = !on,
            cx,
        )];
        if CAPTURE_BLOCK_SUPPORTED {
            boxes.push(self.look_checkbox(
                ("oxi-tray-switch", 1),
                tr(keys::Q_OXI_STREAMER_MODE),
                options.show_tray_streamer,
                |look, on| look.show_tray_streamer = on,
                cx,
            ));
        }
        self.setting_spot(
            &["oxi.tray_rows"],
            div().flex().flex_wrap().px_3().py_2().children(boxes),
            cx,
        )
    }

    fn look_composer_buttons(&self, options: &LookOptions, cx: &mut Context<Self>) -> AnyElement {
        let boxes: Vec<AnyElement> = ComposerButton::ALL
            .into_iter()
            .enumerate()
            .map(|(at, button)| {
                self.look_checkbox(
                    ("oxi-composer-button", at),
                    tr(composer_button_name(button)),
                    options.shows_button(button),
                    move |look, on| look.show_button(button, on),
                    cx,
                )
            })
            .collect();
        self.setting_spot(
            &["oxi.composer_buttons"],
            div().flex().flex_wrap().px_3().py_2().children(boxes),
            cx,
        )
    }

    /// What the message menu shows: its parts, then Oxi's own entries.
    fn message_menu_rows(&self, options: &LookOptions, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tools = oxi::oxi::tools::prefs();
        vec![
            self.look_visibility_row(
                &["oxi.menu_reactions"],
                (keys::MANAGE_PEER_REACTIONS, None),
                options.menu_reactions,
                |this, shown, cx| this.set_look(cx, |look| look.menu_reactions = shown),
                cx,
            ),
            self.look_visibility_row(
                &["oxi.menu_views"],
                (keys::Q_OXI_LOOK_VIEWS, None),
                options.menu_views,
                |this, shown, cx| this.set_look(cx, |look| look.menu_views = shown),
                cx,
            ),
            self.look_visibility_row(
                &["oxi.message_details"],
                (
                    keys::Q_OXI_DETAILS_TITLE,
                    Some(keys::Q_OXI_TOOLS_DETAILS_ABOUT),
                ),
                tools.details,
                |this, shown, cx| this.set_tool_prefs(cx, |prefs| prefs.details = shown),
                cx,
            ),
            self.look_visibility_row(
                &["oxi.message_repeat"],
                (
                    keys::Q_OXI_REPEAT_MESSAGE,
                    Some(keys::Q_OXI_TOOLS_REPEAT_ABOUT),
                ),
                tools.repeat,
                |this, shown, cx| this.set_tool_prefs(cx, |prefs| prefs.repeat = shown),
                cx,
            ),
            self.look_visibility_row(
                &["oxi.menu_user_messages"],
                (
                    keys::Q_OXI_USER_MESSAGES,
                    Some(keys::Q_OXI_USER_MESSAGES_ABOUT),
                ),
                tools.user_messages,
                |this, shown, cx| this.set_tool_prefs(cx, |prefs| prefs.user_messages = shown),
                cx,
            ),
            self.look_visibility_row(
                &["oxi.menu_hide_message"],
                (
                    keys::Q_OXI_HIDE_MESSAGE,
                    Some(keys::Q_OXI_HIDE_MESSAGE_ABOUT),
                ),
                tools.hide,
                |this, shown, cx| this.set_tool_prefs(cx, |prefs| prefs.hide = shown),
                cx,
            ),
            self.look_visibility_row(
                &["oxi.menu_filters"],
                (
                    keys::Q_OXI_MENU_FILTERS,
                    Some(keys::Q_OXI_MENU_FILTERS_ABOUT),
                ),
                tools.add_filter,
                |this, shown, cx| this.set_tool_prefs(cx, |prefs| prefs.add_filter = shown),
                cx,
            ),
        ]
    }

    /// `words`: the title and what it does.
    fn look_visibility_row(
        &self,
        ids: &'static [&'static str],
        words: (Key, Option<Key>),
        shown: MenuVisibility,
        save: fn(&mut Self, MenuVisibility, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = ids.first().copied().unwrap_or_default();
        let segments = MenuVisibility::ALL
            .into_iter()
            .enumerate()
            .map(|(at, choice)| {
                let current = choice == shown;
                Button::new((id, at))
                    .label(tr(visibility_name(choice)))
                    .selected(current)
                    .when(current, |button| button.primary())
            });
        let control = ButtonGroup::new(id)
            .small()
            .children(segments)
            .on_click(cx.listener(move |this, picked: &Vec<usize>, _, cx| {
                let choice = picked.first().and_then(|&at| MenuVisibility::ALL.get(at));
                if let Some(&choice) = choice {
                    save(this, choice, cx);
                }
            }));
        let row = choice_row(tr(words.0), words.1.map(tr), control, cx);
        self.setting_spot(ids, row, cx)
    }
}
