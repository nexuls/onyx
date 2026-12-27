//! The last steps: smaller, turned as the camera says, and in the order of the screen.

use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, RgbaImage};

use super::Raw;
use crate::picture::{Decoded, Picture, Side, Size};

/// Up to here the better way is used. For more pixels it needs too much memory, and the
/// difference can hardly be seen.
const FINE: u32 = 2048;

pub(super) fn finish(raw: Raw, side: Side) -> Decoded {
    let Raw {
        image,
        original,
        turn,
    } = raw;
    let alpha = image.color().has_alpha();
    let mut image = shrink(image, side.get().into(), alpha);
    image.apply_orientation(turn);
    let mut pixels = image.into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let original = match turn {
        Orientation::NoTransforms
        | Orientation::Rotate180
        | Orientation::FlipHorizontal
        | Orientation::FlipVertical => original,
        Orientation::Rotate90
        | Orientation::Rotate270
        | Orientation::Rotate90FlipH
        | Orientation::Rotate270FlipH => {
            let Size { width, height } = original;
            Size {
                width: height,
                height: width,
            }
        }
    };
    Decoded {
        picture: into_picture(pixels),
        original,
    }
}

pub(super) fn into_picture(pixels: RgbaImage) -> Picture {
    let (width, height) = pixels.dimensions();
    Picture::new(Size { width, height }, pixels.into_raw())
        .expect("decoders refuse empty pictures, and an image has all its pixels")
}

/// Makes one of our own pictures smaller. It does not matter here that red and blue have
/// changed places.
pub(crate) fn smaller_picture(picture: Picture, side: Side) -> Picture {
    let Size { width, height } = picture.size();
    if width.max(height) <= side.get().into() {
        return picture;
    }
    let pixels = RgbaImage::from_raw(width, height, picture.into_pixels())
        .expect("a picture has as many pixels as its size says");
    into_picture(shrink(pixels.into(), side.get().into(), true).into_rgba8())
}

fn shrink(image: DynamicImage, side: u32, alpha: bool) -> DynamicImage {
    if image.width().max(image.height()) <= side {
        return image;
    }
    if !alpha {
        return smaller(image, side);
    }
    // Pixels that cannot be seen have a colour too, mostly black. It must not count, or
    // the edges of icons get dark.
    let mut pixels = image.into_rgba8();
    for pixel in pixels.pixels_mut() {
        let [colours @ .., alpha] = &mut pixel.0;
        for colour in colours {
            *colour = scale(*colour, (*alpha).into(), 255);
        }
    }
    let mut pixels = smaller(pixels.into(), side).into_rgba8();
    for pixel in pixels.pixels_mut() {
        let [colours @ .., alpha] = &mut pixel.0;
        for colour in colours {
            *colour = scale(*colour, 255, (*alpha).max(1).into());
        }
    }
    pixels.into()
}

fn scale(value: u8, by: u32, of: u32) -> u8 {
    u8::try_from((u32::from(value) * by + of / 2) / of).unwrap_or(u8::MAX)
}

/// Quickly to twice the size, and then with care.
fn smaller(image: DynamicImage, side: u32) -> DynamicImage {
    if side > FINE {
        return image.thumbnail(side, side);
    }
    let image = if image.width().max(image.height()) > 2 * side {
        image.thumbnail(2 * side, 2 * side)
    } else {
        image
    };
    image.resize(side, side, FilterType::Triangle)
}
