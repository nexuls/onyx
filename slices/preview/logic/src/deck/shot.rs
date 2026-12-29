//! [`Shot`]: a slide as a picture for somebody else, who gets no document (TLK-02).

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{FilterType, resize};
use image::{ImageEncoder as _, RgbImage};

use super::Deck;
use crate::document::PageSize;
use crate::picture::Picture;
use crate::queue::PreviewError;
use crate::wire::PagePart;

/// The longer side in pixels. Enough for the screen of a laptop, at 100 to 300 KB.
const FULL: f32 = 1600.0;
/// For a grid of all slides.
const SMALL: u32 = 320;
const QUALITY: u8 = 82;
const SMALL_QUALITY: u8 = 70;

/// A slide twice, both packed as JPEG.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shot {
    /// To be looked at.
    pub full: Vec<u8>,
    /// To be found among others.
    pub small: Vec<u8>,
}

impl Deck {
    /// Takes a picture of a slide, without what was drawn on it. The question is asked now,
    /// and the rest is work for another thread. `None` if the slide cannot be drawn.
    pub fn shot(&self, slide: usize) -> impl Future<Output = Option<Shot>> + Send + use<> {
        let part = self.pages().get(slide).map(|size| whole(*size));
        let answer = part.and_then(|part| self.part(slide, part)());
        async move {
            let picture: Result<Picture, PreviewError> = answer?.recv().await.ok()?;
            pack(&picture.ok()?)
        }
    }
}

/// All of a page, as large as it is sent.
fn whole(size: PageSize) -> PagePart {
    let scale = FULL / size.width.max(size.height);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "both are between 1 and the longer side"
    )]
    let short = |length: f32| (length * scale).round().clamp(1.0, FULL) as u16;
    PagePart {
        scale,
        left: 0,
        top: 0,
        width: short(size.width),
        height: short(size.height),
    }
}

fn pack(picture: &Picture) -> Option<Shot> {
    let size = picture.size();
    let paper = |color: u8, opacity: u8| {
        let (color, opacity) = (u16::from(color), u16::from(opacity));
        u8::try_from((color * opacity + 255 * (255 - opacity)) / 255).unwrap_or(u8::MAX)
    };
    let pixels = picture.pixels().as_chunks::<4>().0.iter();
    let pixels = pixels.flat_map(|it| [it[2], it[1], it[0]].map(|color| paper(color, it[3])));
    let full = RgbImage::from_raw(size.width, size.height, pixels.collect())?;
    let longer = size.width.max(size.height);
    let less = |length: u32| (length * SMALL.min(longer) / longer).max(1);
    let small = resize(
        &full,
        less(size.width),
        less(size.height),
        FilterType::Triangle,
    );
    Some(Shot {
        full: jpeg(&full, QUALITY)?,
        small: jpeg(&small, SMALL_QUALITY)?,
    })
}

fn jpeg(picture: &RgbImage, quality: u8) -> Option<Vec<u8>> {
    let mut packed = Cursor::new(Vec::new());
    let encoder = JpegEncoder::new_with_quality(&mut packed, quality);
    let (width, height) = picture.dimensions();
    let written = encoder.write_image(picture, width, height, image::ExtendedColorType::Rgb8);
    if let Err(error) = written {
        log::warn!("a slide cannot be packed: {error}");
        return None;
    }
    Some(packed.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::Size;

    #[test]
    fn a_slide_is_packed_twice_in_its_own_colours() {
        let size = Size {
            width: 1600,
            height: 900,
        };
        // Blue, and half of it cannot be seen, so the paper shines through.
        let pixels = [200, 0, 0, 255].repeat(1600 * 450);
        let clear = [0, 0, 0, 0].repeat(1600 * 450);
        let picture = Picture::new(size, [pixels, clear].concat()).unwrap();
        let shot = pack(&picture).unwrap();
        let small = image::load_from_memory(&shot.small).unwrap().to_rgb8();
        assert_eq!(small.dimensions(), (320, 180));
        let full = image::load_from_memory(&shot.full).unwrap().to_rgb8();
        assert_eq!(full.dimensions(), (1600, 900));
        let [red, _, blue] = full.get_pixel(800, 100).0;
        assert!(red < 20 && blue > 180);
        assert!(full.get_pixel(800, 800).0.iter().all(|it| *it > 250));
    }

    #[test]
    fn a_page_of_any_shape_fits() {
        for (width, height) in [(960.0, 540.0), (1.0, 5000.0), (595.0, 842.0)] {
            let part = whole(PageSize { width, height });
            assert!(part.width.max(part.height) == 1600 && part.width.min(part.height) >= 1);
        }
    }
}
