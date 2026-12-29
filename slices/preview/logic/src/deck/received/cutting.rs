//! Which pixels of a picture show a part of a slide.

use crate::document::PageSize;
use crate::picture::{Picture, Size};
use crate::wire::PagePart;

/// Whether a part is the whole slide. A pixel less comes from rounding.
pub(super) fn covers_all(page: PageSize, part: PagePart) -> bool {
    let ends = |length: u16, points: f32| f32::from(length) + 1.0 >= points * part.scale;
    (part.left, part.top) == (0, 0)
        && ends(part.width, page.width)
        && ends(part.height, page.height)
}

/// Cuts a part out of the picture of a whole slide, in the pixels that the picture has.
/// `None` if nothing of it is on the slide.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "a picture has at most a few thousand pixels on each side"
)]
pub(super) fn cut(picture: &Picture, page: PageSize, part: PagePart) -> Option<Picture> {
    let Size { width, height } = picture.size();
    let along = |from: u32, length: u16, points: f32, pixels: u32| {
        let pixel = |it: f32| (it / (points * part.scale) * pixels as f32).round() as u32;
        let start = pixel(from as f32).min(pixels.saturating_sub(1));
        let end = pixel(from as f32 + f32::from(length)).clamp(start + 1, pixels);
        (start as usize, end as usize)
    };
    let (left, right) = along(part.left, part.width, page.width, width);
    let (top, bottom) = along(part.top, part.height, page.height, height);
    let row = width as usize * 4;
    let rows = picture.pixels().chunks_exact(row).take(bottom).skip(top);
    let pixels = rows.flat_map(|row| &row[left * 4..right * 4]).copied();
    let size = Size {
        width: (right - left) as u32,
        height: (bottom - top) as u32,
    };
    Picture::new(size, pixels.collect())
}
