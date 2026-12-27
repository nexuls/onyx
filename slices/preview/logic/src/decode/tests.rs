//! Small pictures, made here in every format.

use std::io::{Cursor, Write as _};

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder as _, Rgb, RgbImage, Rgba, RgbaImage};

use super::*;

const RED: [u8; 4] = [0, 0, 255, 255];
const BLUE: [u8; 4] = [255, 0, 0, 255];

fn file(content: &[u8]) -> File {
    let mut file = tempfile().unwrap();
    file.write_all(content).unwrap();
    file.rewind().unwrap();
    file
}

fn tempfile() -> std::io::Result<File> {
    // Without a name it is gone with its last user.
    let tree = onyx_testkit::Tree::new(&["file"]);
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(tree.at("file"))
}

fn read(content: &[u8], side: u16) -> Result<Decoded, Unreadable> {
    decode(file(content), Side::new(side))
}

/// 40 × 20 pixels, red on the left and blue on the right.
fn halves() -> RgbImage {
    let (red, blue) = (Rgb([255, 0, 0]), Rgb([0, 0, 255]));
    RgbImage::from_fn(40, 20, |x, _| if x < 20 { red } else { blue })
}

fn save(image: impl Into<DynamicImage>, format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image.into().write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

fn at(decoded: &Decoded, x: u32, y: u32) -> [u8; 4] {
    let Size { width, .. } = decoded.picture.size();
    let place = usize::try_from((y * width + x) * 4).unwrap();
    decoded.picture.pixels()[place..place + 4]
        .try_into()
        .unwrap()
}

/// JPEG and small palettes change colours a little.
fn close(one: [u8; 4], other: [u8; 4]) -> bool {
    one.iter()
        .zip(other)
        .all(|(one, other)| one.abs_diff(other) < 8)
}

fn size(width: u32, height: u32) -> Size {
    Size { width, height }
}

#[test]
fn every_format_shows_the_same_picture() {
    for format in [
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::Gif,
        ImageFormat::WebP,
        ImageFormat::Bmp,
        ImageFormat::Tiff,
        ImageFormat::Ico,
    ] {
        let bytes = if format == ImageFormat::Ico {
            save(DynamicImage::from(halves()).into_rgba8(), format)
        } else {
            save(halves(), format)
        };
        for (side, expected) in [(100, size(40, 20)), (10, size(10, 5))] {
            let decoded = read(&bytes, side).unwrap();
            assert_eq!(decoded.original, size(40, 20), "{format:?}");
            assert_eq!(decoded.picture.size(), expected, "{format:?}");
            let (left, right) = (at(&decoded, 1, 2), at(&decoded, expected.width - 2, 2));
            assert!(
                close(left, RED) && close(right, BLUE),
                "{format:?}: {left:?} {right:?}"
            );
        }
    }
}

#[test]
fn photos_are_turned_as_the_camera_says() {
    // Little numbers first, one field: the top of the picture is on the right (6).
    let exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    let mut bytes = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut bytes, 95);
    encoder.set_exif_metadata(exif.to_vec()).unwrap();
    let image = halves();
    encoder
        .write_image(&image, 40, 20, ExtendedColorType::Rgb8)
        .unwrap();
    for side in [100, 16] {
        let decoded = read(&bytes, side).unwrap();
        let Size { width, height } = decoded.picture.size();
        assert_eq!(decoded.original, size(20, 40));
        assert_eq!(width * 2, height);
        assert!(close(at(&decoded, 1, 1), RED), "the left side is on top");
        assert!(close(at(&decoded, 1, height - 2), BLUE));
    }
}

#[test]
fn grey_photos_and_cut_ones_are_shown() {
    let grey = DynamicImage::from(halves()).into_luma8();
    let decoded = read(&save(grey, ImageFormat::Jpeg), 100).unwrap();
    let [blue, green, red, _] = at(&decoded, 2, 2);
    assert!(blue == green && green == red);

    let noise = RgbImage::from_fn(200, 200, |x, y| {
        Rgb([x * y, x, y].map(|it| u8::try_from(it % 251).unwrap()))
    });
    let mut bytes = save(noise, ImageFormat::Jpeg);
    bytes.truncate(bytes.len() / 2);
    assert_eq!(read(&bytes, 100).unwrap().original, size(200, 200));
}

#[test]
fn edges_of_icons_stay_clean() {
    // Every second column is white, the others cannot be seen and are black.
    let icon = RgbaImage::from_fn(40, 40, |x, _| Rgba([if x % 2 == 0 { 255 } else { 0 }; 4]));
    let decoded = read(&save(icon, ImageFormat::Png), 10).unwrap();
    let [blue, _, _, alpha] = at(&decoded, 5, 5);
    assert!(blue > 250 && (100..160).contains(&alpha), "{blue} {alpha}");
}

#[test]
fn drawings_are_drawn_in_the_size_that_is_asked_for() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 4 2'>\
        <rect width='2' height='2' fill='red'/></svg>";
    let decoded = read(svg.as_bytes(), 200).unwrap();
    assert_eq!(
        (decoded.picture.size(), decoded.original),
        (size(200, 100), size(4, 2))
    );
    assert_eq!((at(&decoded, 99, 50), at(&decoded, 101, 50)), (RED, [0; 4]));
}

#[test]
fn drawings_get_nothing_from_outside() {
    let tree = onyx_testkit::Tree::new(&["secret.png"]);
    let secret = tree.at("secret.png");
    std::fs::OpenOptions::new()
        .write(true)
        .open(&secret)
        .and_then(|mut it| it.write_all(&save(halves(), ImageFormat::Png)))
        .unwrap();
    for address in [
        secret.display().to_string(),
        format!("file://{}", secret.display()),
    ] {
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'>\
             <image href='{address}' width='40' height='20'/></svg>"
        );
        let decoded = read(svg.as_bytes(), 40).unwrap();
        assert!(decoded.picture.pixels().iter().all(|it| *it == 0));
    }
}

#[test]
fn text_in_drawings_is_drawn_if_there_are_fonts() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'>\
        <text y='18' font-family='No Such Font'>Onyx</text></svg>";
    let decoded = read(svg.as_bytes(), 40).unwrap();
    let drawn = decoded.picture.pixels().iter().any(|it| *it != 0);
    assert_eq!(
        drawn,
        onyx_platform::confined::font_folders()
            .iter()
            .any(|it| it.exists())
    );
}

#[test]
fn broken_files_say_so() {
    let png = save(halves(), ImageFormat::Png);
    assert_eq!(read(&png[..40], 100), Err(Unreadable::Broken));
    assert_eq!(read(b"<svg", 100), Err(Unreadable::Broken));
    assert_eq!(read(b"just a text", 100), Err(Unreadable::Unknown));
    assert_eq!(read(b"", 100), Err(Unreadable::Unknown));
}
