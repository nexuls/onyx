//! Drawings. They are drawn in the size that is asked for, so they are always sharp.
//!
//! A drawing can name other files and addresses. None of them is ever opened: only what
//! lies in the file itself is shown.

use std::fs::File;
use std::io::Read as _;
use std::sync::Arc;

use image::{ImageFormat, RgbaImage};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{ImageHrefResolver, ImageKind, Options, Tree};

use super::shrink::into_picture;
use crate::picture::{Decoded, Side, Size, Unreadable};

mod fonts;

/// Drawings are text. One that is longer than this would take minutes.
const LONGEST: u64 = 64 << 20;

/// Whether the first bytes of a file look like a drawing.
pub(crate) fn is_drawing(start: &[u8]) -> bool {
    // Compressed. Other files are too, and then fail to be read.
    start.starts_with(&[0x1f, 0x8b]) || start.windows(4).any(|part| part == b"<svg")
}

pub(super) fn read(file: File, side: Side) -> Result<Decoded, Unreadable> {
    let mut bytes = Vec::new();
    let read = file.take(LONGEST + 1).read_to_end(&mut bytes);
    read.map_err(|_| Unreadable::Broken)?;
    if bytes.len() as u64 > LONGEST {
        return Err(Unreadable::TooLarge);
    }
    let tree = Tree::from_data(&bytes, &options()).map_err(|_| Unreadable::Broken)?;
    drop(bytes);
    paint(&tree, side)
}

/// The same for a drawing that is in memory.
pub(crate) fn read_bytes(bytes: &[u8], side: Side) -> Result<Decoded, Unreadable> {
    let tree = Tree::from_data(bytes, &options()).map_err(|_| Unreadable::Broken)?;
    paint(&tree, side)
}

/// A drawing that we have written ourselves. It names its pictures by their number.
pub(crate) fn draw(
    drawing: &str,
    pictures: Vec<Arc<Vec<u8>>>,
    side: Side,
) -> Result<Decoded, Unreadable> {
    let mut options = options();
    options.image_href_resolver.resolve_string = Box::new(move |name, _| {
        let picture = pictures.get(name.parse::<usize>().ok()?)?;
        let format = image::guess_format(picture).ok()?;
        let kinds = [
            (ImageFormat::Png, ImageKind::PNG as fn(_) -> _),
            (ImageFormat::Jpeg, ImageKind::JPEG),
            (ImageFormat::Gif, ImageKind::GIF),
            (ImageFormat::WebP, ImageKind::WEBP),
        ];
        let (_, kind) = kinds.into_iter().find(|(it, _)| *it == format)?;
        Some(kind(Arc::clone(picture)))
    });
    let tree = Tree::from_str(drawing, &options).map_err(|_| Unreadable::Broken)?;
    paint(&tree, side)
}

fn paint(tree: &Tree, side: Side) -> Result<Decoded, Unreadable> {
    let (width, height) = (tree.size().width(), tree.size().height());
    let scale = f32::from(side.get()) / width.max(height);
    let pixels = |length: f32| whole(length * scale).min(side.get().into());
    let mut pixmap = Pixmap::new(pixels(width), pixels(height)).ok_or(Unreadable::TooLarge)?;
    resvg::render(
        tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );

    let mut image = RgbaImage::new(pixmap.width(), pixmap.height());
    for (to, from) in image.pixels_mut().zip(pixmap.pixels()) {
        let colour = from.demultiply();
        to.0 = [colour.blue(), colour.green(), colour.red(), colour.alpha()];
    }
    let original = Size {
        width: whole(width),
        height: whole(height),
    };
    Ok(Decoded {
        picture: into_picture(image),
        original,
    })
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a size is above zero, and the cast stops at the largest number"
)]
fn whole(length: f32) -> u32 {
    (length.round() as u32).max(1)
}

fn options() -> Options<'static> {
    Options {
        image_href_resolver: ImageHrefResolver {
            resolve_data: ImageHrefResolver::default_data_resolver(),
            resolve_string: Box::new(|_, _| None),
        },
        font_resolver: fonts::resolver(),
        ..Options::default()
    }
}
