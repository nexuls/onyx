//! Which pixels of a page to ask for.

use onyx_preview::{Area, PagePart, PageSize};

/// Pixels along each side of a part, at most.
const LARGEST: f32 = 4096.0;

/// All of a page.
pub(super) fn whole(size: PageSize, scale: f32) -> PagePart {
    PagePart {
        scale,
        left: 0,
        top: 0,
        width: short(size.width * scale),
        height: short(size.height * scale),
    }
}

/// The scale for the part in sight. It is less than on screen only in very large windows.
fn close_scale(scale: f32, seen: Area) -> f32 {
    let longer = (seen.right - seen.left).max(seen.bottom - seen.top);
    scale.min(LARGEST / longer)
}

/// The part in sight, and half as much again on each side for the next steps, if there is
/// room for that.
pub(super) fn around(size: PageSize, scale: f32, seen: Area) -> PagePart {
    let scale = close_scale(scale, seen);
    let along = |from: f32, to: f32, length: f32| {
        let seen = to - from;
        let spare = seen.min(LARGEST / scale - seen).max(0.0) / 2.0;
        let from = ((from - spare).max(0.0) * scale).floor();
        let to = ((to + spare).min(length) * scale).ceil();
        (from, short((to - from).min(LARGEST)))
    };
    let (left, width) = along(seen.left, seen.right, size.width);
    let (top, height) = along(seen.top, seen.bottom, size.height);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "both are whole and not below 0"
    )]
    let (left, top) = (left as u32, top as u32);
    PagePart {
        scale,
        left,
        top,
        width,
        height,
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a page has far fewer pixels than these numbers can tell apart"
)]
pub(super) fn covers(part: PagePart, scale: f32, seen: Area) -> bool {
    let (left, top) = (part.left as f32, part.top as f32);
    // A pixel more or less comes from rounding.
    let right = left + f32::from(part.width) + 1.0;
    let bottom = top + f32::from(part.height) + 1.0;
    let wanted = close_scale(scale, seen);
    // Where it changes with each step, a bit less has to do.
    let is_sharp = if wanted < scale {
        (wanted * 0.9..scale).contains(&part.scale)
    } else {
        part.scale.to_bits() == scale.to_bits()
    };
    let scale = part.scale;
    is_sharp
        && left <= seen.left * scale + 1.0
        && top <= seen.top * scale + 1.0
        && right >= seen.right * scale
        && bottom >= seen.bottom * scale
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the cast stops at the limits"
)]
fn short(length: f32) -> u16 {
    length.round().max(1.0) as u16
}
