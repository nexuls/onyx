//! Reads pictures. [`decode`] runs in the helper only, as the files may be broken or hostile.
//!
//! Of a PDF, the first page is the picture, of an office document the one it brings along, and
//! of a program its icon. What a file is, its first bytes say. Its name plays no part.

use std::fs::File;
use std::io::{BufRead, BufReader, Read as _, Seek, SeekFrom};

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder as _, ImageError, ImageFormat, ImageReader, Limits};

use crate::picture::{Decoded, Side, Size, Unreadable};
use crate::{office, pdf, program};

mod jpeg;
mod shrink;
pub(crate) mod svg;

pub(crate) use shrink::smaller_picture;
pub(crate) use svg::is_drawing;
#[cfg(test)]
mod tests;

/// The most memory for the pixels of one picture. Enough for 170 megapixels.
const MOST: u64 = 512 << 20;

/// The most bytes of a file in an archive, once it is unpacked.
pub(crate) const MOST_BYTES: u64 = 64 << 20;

/// How much of a file tells what it is. Drawings may begin with a long comment.
pub(crate) const START: u64 = 4 << 10;

/// A picture as it came out of a file, perhaps lying on its side.
struct Raw {
    image: DynamicImage,
    original: Size,
    turn: Orientation,
}

pub(crate) fn decode(mut file: File, side: Side) -> Result<Decoded, Unreadable> {
    let mut start = Vec::new();
    let read = (&file).take(START).read_to_end(&mut start);
    if read.is_err() || file.rewind().is_err() {
        return Err(Unreadable::Broken);
    }
    if pdf::is_pdf(&start) {
        return pdf::cover(file, side);
    }
    if office::is_package(&start) {
        let twin = file.try_clone().map_err(|_| Unreadable::Broken)?;
        return match office::thumbnail(file, side) {
            Err(Unreadable::Unknown) => program::android::icon(twin, side),
            found => found,
        };
    }
    if let Some(icon) = program::icon(&file, &start, side) {
        return icon;
    }
    let raw = match image::guess_format(&start) {
        Ok(ImageFormat::Jpeg) => match jpeg::read(&file, side) {
            Some(raw) => raw,
            // The other decoder is slower, but forgives more.
            None => read_all(BufReader::new(file), ImageFormat::Jpeg)?,
        },
        Ok(format) => read_all(BufReader::new(file), format)?,
        Err(_) if is_drawing(&start) => return svg::read(file, side),
        Err(_) => return Err(Unreadable::Unknown),
    };
    Ok(shrink::finish(raw, side))
}

/// Reads a picture that was in another file.
pub(crate) fn decode_bytes(
    content: impl BufRead + Seek,
    format: ImageFormat,
    side: Side,
) -> Result<Decoded, Unreadable> {
    Ok(shrink::finish(read_all(content, format)?, side))
}

/// Reads the first picture of a file in full size.
fn read_all(mut content: impl BufRead + Seek, format: ImageFormat) -> Result<Raw, Unreadable> {
    let start = content.seek(SeekFrom::Start(0));
    start.map_err(|_| Unreadable::Broken)?;
    let mut reader = ImageReader::with_format(content, format);
    let mut limits = Limits::default();
    limits.max_alloc = Some(MOST);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|error| reason(&error))?;
    let (width, height) = decoder.dimensions();
    if decoder.total_bytes() > MOST {
        return Err(Unreadable::TooLarge);
    }
    // A picture is fine without it.
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let image = DynamicImage::from_decoder(decoder).map_err(|error| reason(&error))?;
    Ok(Raw {
        image,
        original: Size { width, height },
        turn,
    })
}

fn reason(error: &ImageError) -> Unreadable {
    match error {
        ImageError::Limits(_) => Unreadable::TooLarge,
        ImageError::Unsupported(_) => Unreadable::Unknown,
        ImageError::Decoding(_)
        | ImageError::Encoding(_)
        | ImageError::Parameter(_)
        | ImageError::IoError(_) => Unreadable::Broken,
    }
}
