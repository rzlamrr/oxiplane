//! Settings reads larger than the rest of the app, so its many rows get the
//! air the chat list has. The kit sizes text, icons, controls and spacing in
//! rems, so a bigger rem for this subtree grows every page together without
//! each page knowing. Dialogs and privacy popups over Settings are drawn
//! elsewhere and take the same rem ([`over_settings`]), so a setting reads the
//! same on its page and in the box it opens.

use gpui_kit::*;

/// How much larger than the app's own rem Settings is. Multiplies the user's
/// font size, and Interface scale still applies on top.
pub(super) const SETTINGS_SCALE: f32 = 1.125;

/// `child`, laid out and painted with the Settings rem.
pub(in crate::ui) struct SettingsScale {
    child: AnyElement,
}

impl SettingsScale {
    pub(in crate::ui) fn new(child: impl IntoElement) -> Self {
        Self {
            child: child.into_any_element(),
        }
    }
}

/// `surface` in the Settings rem when it opens over Settings.
pub(in crate::ui) fn over_settings(surface: AnyElement, settings: bool) -> AnyElement {
    if settings {
        SettingsScale::new(surface).into_any_element()
    } else {
        surface
    }
}

fn scaled<R>(window: &mut Window, f: impl FnOnce(&mut Window) -> R) -> R {
    let rem = window.rem_size() * SETTINGS_SCALE;
    window.with_rem_size(Some(rem), f)
}

impl Element for SettingsScale {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let layout_id = scaled(window, |window| self.child.request_layout(window, cx));
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        scaled(window, |window| {
            self.child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        scaled(window, |window| self.child.paint(window, cx));
    }
}
