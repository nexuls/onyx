//! Photos, made smaller while they are decoded.
//!
//! JPEG keeps coarse and fine parts apart. A small picture needs only the coarse ones,
//! which takes a sixth of the time and a fraction of the memory.

use std::fs::File;
use std::io::BufReader;

use image::metadata::Orientation;
use image::{DynamicImage, GrayImage, ImageBuffer, RgbImage};
use jpeg_decoder::{Decoder, PixelFormat};

use super::{MOST, Raw};
use crate::picture::{Side, Size};

/// Returns `None` when something is wrong with the file, or just unusual.
pub(super) fn read(file: &File, side: Side) -> Option<Raw> {
    let mut decoder = Decoder::new(BufReader::new(file));
    decoder.set_max_decoding_buffer_size(usize::try_from(MOST).ok()?);
    decoder.read_info().ok()?;
    let full = decoder.info()?;
    let original = Size {
        width: full.width.into(),
        height: full.height.into(),
    };
    // The result is at least as large, and at most twice.
    decoder.scale(side.get(), side.get()).ok()?;
    let pixels = decoder.decode().ok()?;

    let small = decoder.info()?;
    let (width, height) = (small.width.into(), small.height.into());
    let image: DynamicImage = match small.pixel_format {
        PixelFormat::L8 => GrayImage::from_raw(width, height, pixels)?.into(),
        PixelFormat::RGB24 => RgbImage::from_raw(width, height, pixels)?.into(),
        PixelFormat::CMYK32 => RgbImage::from_raw(width, height, from_inks(&pixels))?.into(),
        PixelFormat::L16 => {
            let (pairs, _) = pixels.as_chunks();
            let pixels = pairs.iter().map(|pair| u16::from_ne_bytes(*pair)).collect();
            let image: ImageBuffer<image::Luma<u16>, _> =
                ImageBuffer::from_raw(width, height, pixels)?;
            image.into()
        }
    };
    let turn = decoder.exif_data().and_then(Orientation::from_exif_chunk);
    Some(Raw {
        image,
        original,
        turn: turn.unwrap_or(Orientation::NoTransforms),
    })
}

/// Four inks for a printer. Without its profile this is only close to the real colours.
fn from_inks(pixels: &[u8]) -> Vec<u8> {
    let (pixels, _) = pixels.as_chunks::<4>();
    let light = |ink: u8| 255 - u16::from(ink);
    let mix = |ink, black| u8::try_from(light(ink) * light(black) / 255).unwrap_or(u8::MAX);
    let colours = pixels.iter().map(|&[cyan, magenta, yellow, black]| {
        [mix(cyan, black), mix(magenta, black), mix(yellow, black)]
    });
    colours.flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inks_darken_the_paper() {
        let inks = [0, 0, 0, 0, 0, 0, 0, 255, 255, 0, 0, 0, 0, 0, 255, 128];
        let colours = [255, 255, 255, 0, 0, 0, 0, 255, 255, 127, 127, 0];
        assert_eq!(from_inks(&inks), colours);
    }
}
