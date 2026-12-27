//! Paints the pictures of a page.

use gpui_kit::prelude::*;
use gpui_kit::{Bounds, Corners, Pixels, Point, canvas, point, px, size};
use onyx_preview::{Area, PagePart};

use super::Drawn;

/// Draws a page, however old its picture is. `scale` counts our pixels for each point.
pub(crate) fn picture(drawn: Vec<Drawn>, scale: f32, density: f32) -> impl IntoElement + use<> {
    rounded_picture(drawn, scale, density, px(0.0))
}

/// The same with round corners, for small ones.
pub(crate) fn rounded_picture(
    drawn: Vec<Drawn>,
    scale: f32,
    density: f32,
    corner: Pixels,
) -> impl IntoElement + use<> {
    canvas(
        |_, _, _| (),
        move |page, (), window, _| {
            // Letters are sharp only if each pixel falls on one of the screen.
            let snap = |length: Pixels| px((f32::from(length) * density).round() / density);
            let origin = point(snap(page.origin.x), snap(page.origin.y));
            for Drawn { image, part, .. } in drawn {
                let place = on_page(origin, of(part), scale);
                let painted =
                    window.paint_image(page, place, Corners::all(corner), image, 0, false);
                if let Err(error) = painted {
                    log::warn!("a page could not be drawn: {error}");
                }
            }
        },
    )
    .absolute()
    .size_full()
}

/// Where a part of a page is, in points.
#[expect(
    clippy::cast_precision_loss,
    reason = "a page has far fewer pixels than these numbers can tell apart"
)]
fn of(part: PagePart) -> Area {
    let (left, top) = (part.left as f32, part.top as f32);
    Area {
        left: left / part.scale,
        top: top / part.scale,
        right: (left + f32::from(part.width)) / part.scale,
        bottom: (top + f32::from(part.height)) / part.scale,
    }
}

/// Where an area of a page is in the window.
pub(crate) fn on_page(origin: Point<Pixels>, area: Area, scale: f32) -> Bounds<Pixels> {
    let corner = origin + point(px(area.left * scale), px(area.top * scale));
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    Bounds::new(corner, size(px(width * scale), px(height * scale)))
}
