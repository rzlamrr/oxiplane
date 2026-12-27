//! Files change places before they are sent: a photo or video dragged onto
//! another, or a file row onto another, takes its place and the ones
//! between move up. The message goes out in the order the box shows.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::OxiApp;
use crate::ui::composer_sends::TrayItem;
use gpui_kit::component::*;
use gpui_kit::*;
use std::path::PathBuf;

/// The two lists of the box. A file stays in its own: a photo dropped on a
/// file row would not show where it went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BoxList {
    Media,
    Files,
}

/// A file of the box under the pointer, on its way to another place.
#[derive(Clone)]
pub(super) struct TrayDrag {
    pub(super) item: TrayItem,
    pub(super) list: BoxList,
    pub(super) name: SharedString,
    pub(super) picture: Option<PathBuf>,
}

impl TrayDrag {
    /// Whether dropping on `target` of `list` would change anything.
    fn moves_to(&self, list: BoxList, target: &TrayItem) -> bool {
        self.list == list && self.item != *target
    }
}

/// The side of a dragged picture.
const GHOST_SIDE: f32 = 72.;

/// What follows the pointer: the picture, or the name of a file without
/// one. GPUI keeps the ghost's corner as far from the pointer as the
/// tile's was, so a press low on a big tile would leave a small ghost
/// behind; `held`, the pressed point, brings it back under the pointer.
struct TrayGhost {
    name: SharedString,
    picture: Option<PathBuf>,
    held: Point<Pixels>,
}

impl Render for TrayGhost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (ghost, reach) = match self.picture.clone() {
            Some(path) => (
                div()
                    .size(px(GHOST_SIDE))
                    .rounded_lg()
                    .overflow_hidden()
                    .bg(theme.muted)
                    .shadow_md()
                    .opacity(0.9)
                    .child(img(path).size_full().object_fit(ObjectFit::Cover)),
                point(px(-GHOST_SIDE / 2.), px(-GHOST_SIDE / 2.)),
            ),
            None => (
                div()
                    .max_w(px(240.))
                    .px_3()
                    .py_1p5()
                    .rounded_lg()
                    .bg(theme.popover)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_md()
                    .text_sm()
                    .text_color(theme.popover_foreground)
                    .truncate()
                    .child(self.name.clone()),
                // Beside the pointer: the name under it stays readable.
                point(px(12.), px(12.)),
            ),
        };
        let at = self.held + reach;
        div().pl(at.x.max(px(0.))).pt(at.y.max(px(0.))).child(ghost)
    }
}

/// Makes a tile or a file row draggable onto, and a drop target for, the
/// others of its list. The only one of its list stays as it is.
pub(super) fn reorderable<E>(
    element: E,
    drag: Option<TrayDrag>,
    alone: bool,
    cx: &mut Context<OxiApp>,
) -> E
where
    E: StatefulInteractiveElement + Styled,
{
    let Some(drag) = drag.filter(|_| !alone) else {
        return element;
    };
    let (list, target) = (drag.list, drag.item.clone());
    let accepts = target.clone();
    element
        .on_drag(drag, |drag: &TrayDrag, held, _, cx| {
            cx.new(|_| TrayGhost {
                name: drag.name.clone(),
                picture: drag.picture.clone(),
                held,
            })
        })
        .can_drop(move |dragged, _, _| {
            dragged
                .downcast_ref::<TrayDrag>()
                .is_some_and(|drag| drag.moves_to(list, &accepts))
        })
        .drag_over::<TrayDrag>(move |style, _, _, cx| match list {
            // The picture covers a tile's background.
            BoxList::Media => style.opacity(0.55),
            BoxList::Files => style.bg(cx.theme().primary.opacity(0.12)),
        })
        .on_drop(cx.listener(move |this, drag: &TrayDrag, _, cx| {
            this.move_tray_item(&drag.item, &target, cx)
        }))
}

impl OxiApp {
    /// `item` takes `target`'s place in the open tray. Nothing happens when
    /// either has left it (removed or sent from another window meanwhile).
    pub(super) fn move_tray_item(
        &mut self,
        item: &TrayItem,
        target: &TrayItem,
        cx: &mut Context<Self>,
    ) {
        let (Some(from), Some(to)) = (self.tray_index_of(item), self.tray_index_of(target)) else {
            return;
        };
        if from == to {
            return;
        }
        self.update_pending_attachments(|tray| {
            if from < tray.len() && to < tray.len() {
                let moved = tray.remove(from);
                tray.insert(to, moved);
            }
        });
        cx.notify();
    }
}
