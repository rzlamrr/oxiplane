//! The pixels of a message shot. The box shows the messages in a scrolling
//! card; the picture is that card drawn by the window's own renderer, a
//! screenful at a time, with everything else on screen left out
//! ([`Window::set_paint_filter`]). Where the card paints nothing the picture
//! is transparent.

use gpui_kit::*;
use image::RgbaImage;
use std::cell::Cell;
use std::rc::Rc;

/// The tag of the card, the one thing the paint filter lets through.
pub(super) const CARD_TAG: &str = "message-shot-card";

/// The tallest picture, in device pixels. A selection that needs more is
/// refused: no picture viewer is happy with it.
const MAX_HEIGHT: u32 = 30_000;

/// Where the card is drawn. Shared with the elements that measure it.
#[derive(Clone, Default)]
pub(super) struct ShotFrame {
    pub(super) scroll: ScrollHandle,
    /// The whole card, the part scrolled out of sight included.
    pub(super) card: Rc<Cell<Bounds<Pixels>>>,
}

/// The card as a picture, premultiplied. The window shows its last frame
/// again when this returns. `None` when the renderer has no readback, or
/// the card is empty or too tall.
pub(super) fn take(frame: &ShotFrame, window: &mut Window, cx: &mut App) -> Option<RgbaImage> {
    let offset = frame.scroll.offset();
    window.set_paint_filter(Some(PaintFilter {
        allows: Rc::new(|tags| tags.iter().any(|tag| tag == CARD_TAG)),
        hidden: transparent_black(),
        shown: transparent_black(),
    }));
    let picture = stitch(frame, window, cx);
    window.set_paint_filter(None);
    frame.scroll.set_offset(offset);
    // The filtered frame must never be presented: draw a full one now.
    window.refresh();
    window.draw(cx).clear(cx);
    picture
}

fn stitch(frame: &ShotFrame, window: &mut Window, cx: &mut App) -> Option<RgbaImage> {
    let scale = window.scale_factor();
    let device = |length: Pixels| (f32::from(length) * scale).round() as i64;
    let mut picture: Option<RgbaImage> = None;
    let mut filled = 0;
    loop {
        let down = px(-(filled as f32) / scale);
        frame.scroll.set_offset(point(px(0.), down));
        window.refresh();
        window.draw(cx).clear(cx);
        let card = frame.card.get();
        let view = frame.scroll.bounds();
        let size = (
            u32::try_from(device(card.size.width)).ok()?,
            u32::try_from(device(card.size.height)).ok()?,
        );
        if size.0 == 0 || size.1 == 0 || size.1 > MAX_HEIGHT {
            return None;
        }
        let picture = picture.get_or_insert_with(|| RgbaImage::new(size.0, size.1));
        let screen = crate::ui::agent_driver_shot::read_frame(window).ok()?;
        let (left, top) = (device(card.origin.x), device(card.origin.y));
        let seen = device(view.top()).max(top)..device(view.bottom()).min(top + i64::from(size.1));
        let next = copy_rows(&screen, picture, (left, top), seen);
        if next <= filled {
            // Nothing new came into sight.
            return None;
        }
        filled = next;
        if filled >= picture.height() {
            return Some(std::mem::take(picture));
        }
    }
}

/// Copy the rows `seen` of `screen` into `picture`, whose corner is at
/// `corner` on the screen. Returns the first row of the picture still
/// missing.
fn copy_rows(
    screen: &RgbaImage,
    picture: &mut RgbaImage,
    corner: (i64, i64),
    seen: std::ops::Range<i64>,
) -> u32 {
    let mut end = 0;
    for y in seen.start.max(0)..seen.end.min(i64::from(screen.height())) {
        let (Ok(from), Ok(to)) = (u32::try_from(y), u32::try_from(y - corner.1)) else {
            continue;
        };
        if to >= picture.height() {
            break;
        }
        for x in 0..picture.width() {
            let at = u32::try_from(i64::from(x) + corner.0).ok();
            if let Some(pixel) = at.and_then(|at| screen.get_pixel_checked(at, from)) {
                picture.put_pixel(x, to, *pixel);
            }
        }
        end = to + 1;
    }
    end
}

/// `picture` as a PNG. PNG keeps colour and opacity apart, so the
/// premultiplied readback is divided back. Runs off the UI thread.
pub(super) fn png(mut picture: RgbaImage) -> Option<Vec<u8>> {
    for pixel in picture.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        if a != 0 && a != 255 {
            let plain = |channel: u8| {
                let value = (u16::from(channel) * 255 + u16::from(a) / 2) / u16::from(a);
                u8::try_from(value).unwrap_or(u8::MAX)
            };
            pixel.0 = [plain(r), plain(g), plain(b), a];
        }
    }
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut bytes, image::ImageFormat::Png)
        .ok()
        .map(|()| bytes.into_inner())
}

#[cfg(test)]
mod tests {
    use super::{copy_rows, png};
    use image::{Rgba, RgbaImage};

    #[test]
    fn rows_land_where_the_card_is_scrolled_to() {
        // A screen whose rows are numbered, a card 2 wide and 6 tall whose
        // top is two rows above the view.
        let screen = RgbaImage::from_fn(4, 8, |x, y| Rgba([x as u8, y as u8, 0, 255]));
        let mut picture = RgbaImage::new(2, 6);
        let next = copy_rows(&screen, &mut picture, (1, 1), 3..6);
        assert_eq!(next, 5, "the card's rows 2, 3 and 4 were in sight");
        assert_eq!(picture.get_pixel(0, 2).0, [1, 3, 0, 255]);
        assert_eq!(picture.get_pixel(1, 4).0, [2, 5, 0, 255]);
        assert_eq!(picture.get_pixel(0, 1).0, [0; 4], "not in sight");
        assert_eq!(picture.get_pixel(0, 5).0, [0; 4]);
    }

    #[test]
    fn a_card_past_the_screen_edge_is_cut_not_wrapped() {
        let screen = RgbaImage::from_pixel(2, 2, Rgba([9, 9, 9, 255]));
        let mut picture = RgbaImage::new(3, 3);
        assert_eq!(copy_rows(&screen, &mut picture, (-1, 0), 0..3), 2);
        assert_eq!(picture.get_pixel(0, 0).0, [0; 4]);
        assert_eq!(picture.get_pixel(1, 1).0, [9, 9, 9, 255]);
    }

    #[test]
    fn a_half_clear_pixel_gets_its_colour_back() {
        let picture = RgbaImage::from_pixel(1, 1, Rgba([64, 0, 128, 128]));
        let png = png(picture).expect("encodes");
        let read = image::load_from_memory(&png).expect("a PNG").to_rgba8();
        assert_eq!(read.get_pixel(0, 0).0, [128, 0, 255, 128]);
    }
}
