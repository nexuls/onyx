//! Photos and drawings: how large they are, and what the camera wrote down (EXIF).

use std::fs::File;
use std::io::BufReader;

use imagesize::ImageType;
use jiff::civil::DateTime;
use nom_exif::{EntryValue, Exif, ExifTag, GPSInfo, IfdIndex, MediaParser, MediaSource};

use super::{Detail, again, line};

/// The library has no name for this one.
const ARTIST: u16 = 0x013B;

pub(super) fn read(file: &File) -> Vec<Detail> {
    let source = MediaSource::seekable(file).ok();
    let exif = source.and_then(|source| MediaParser::new().parse_exif(source).ok());
    let exif = exif.map(Exif::from);
    let mut found: Vec<_> = dimensions(file, exif.as_ref()).into_iter().collect();
    if let Some(exif) = exif {
        found.extend(from_camera(&exif));
    }
    found
}

fn dimensions(file: &File, exif: Option<&Exif>) -> Option<Detail> {
    let kind = imagesize::reader_type(BufReader::new(again(file).ok()?)).ok()?;
    let size = imagesize::reader_size(BufReader::new(again(file).ok()?)).ok()?;
    let (width, height) = (size.width as u64, size.height as u64);
    // Cameras store a photo as the sensor lies, and note how to turn it. The other
    // formats turn it in a way of their own.
    let turned = matches!(kind, ImageType::Jpeg | ImageType::Tiff)
        && exif
            .and_then(|exif| exif.get(ExifTag::Orientation)?.try_as_integer())
            .is_some_and(|turn| (5..=8).contains(&turn));
    let (width, height) = if turned {
        (height, width)
    } else {
        (width, height)
    };
    (width > 0 && height > 0).then_some(Detail::Dimensions { width, height })
}

fn from_camera(exif: &Exif) -> impl Iterator<Item = Detail> {
    let words = |tag| line(exif.get(tag)?.as_str()?);
    let number = |tag| number(exif.get(tag)?);
    let artist = exif.get_by_code(IfdIndex::MAIN, ARTIST);
    let artist = artist.and_then(EntryValue::as_str);
    let sensitivity = number(ExifTag::ISOSpeedRatings);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "it is above zero, and too large numbers stop at the end"
    )]
    let sensitivity = sensitivity.map(|value| Detail::Sensitivity(value as u32));
    [
        words(ExifTag::ImageDescription).map(Detail::Description),
        taken(exif).map(Detail::Taken),
        camera(words(ExifTag::Make), words(ExifTag::Model)).map(Detail::Camera),
        words(ExifTag::LensModel).map(Detail::Lens),
        number(ExifTag::FNumber).map(Detail::Aperture),
        number(ExifTag::ExposureTime).map(Detail::Exposure),
        sensitivity,
        number(ExifTag::FocalLength).map(Detail::FocalLength),
        exif.gps_info().and_then(place),
        artist.and_then(line).map(Detail::Author),
        words(ExifTag::Copyright).map(Detail::Copyright),
        words(ExifTag::Software).map(Detail::Program),
    ]
    .into_iter()
    .flatten()
}

/// A number above zero. Cameras write zero for what they do not know.
fn number(value: &EntryValue) -> Option<f64> {
    // Some lists hold a single number.
    let first = || value.as_u16_slice()?.first().copied().map(f64::from);
    #[allow(clippy::cast_precision_loss, reason = "enough for what cameras say")]
    let whole = || value.try_as_integer().map(|value| value as f64);
    let fraction = value.as_urational().and_then(|value| value.to_f64());
    let found = fraction.or_else(whole).or_else(first)?;
    (found.is_finite() && found > 0.0).then_some(found)
}

fn taken(exif: &Exif) -> Option<DateTime> {
    let value = exif.get(ExifTag::DateTimeOriginal);
    let value = value.or_else(|| exif.get(ExifTag::CreateDate))?;
    // The zone would only confuse: people remember the hour where they were.
    let local = value.as_datetime()?.into_naive().to_string();
    local.replace(' ', "T").parse().ok()
}

/// Most cameras begin their name with that of the maker, some do not.
pub(super) fn camera(maker: Option<String>, model: Option<String>) -> Option<String> {
    match (maker, model) {
        (Some(maker), Some(model)) => {
            let first = |text: &str| text.split(' ').next().unwrap_or_default().to_lowercase();
            if first(&maker) == first(&model) {
                Some(model)
            } else {
                Some(format!("{maker} {model}"))
            }
        }
        (maker, model) => model.or(maker),
    }
}

pub(super) fn place(gps: &GPSInfo) -> Option<Detail> {
    let (latitude, longitude) = (gps.latitude_decimal()?, gps.longitude_decimal()?);
    let is_there = latitude.abs() <= 90.0 && longitude.abs() <= 180.0;
    // Without reception, cameras write a place in the sea south of Ghana.
    let is_known = latitude != 0.0 || longitude != 0.0;
    (is_there && is_known).then_some(Detail::Place {
        latitude,
        longitude,
    })
}
