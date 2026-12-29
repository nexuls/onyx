//! Small pictures, and where they are kept.

use super::*;
use crate::picture::Size;

fn thumbnail(previews: &Previews, tree: &Tree, name: &str, side: u16) -> Result<Picture, String> {
    let path = AbsPath::parse(tree.at(name)).unwrap();
    let answer = previews.thumbnail(path, Side::new(side), Reach::LocalDrives);
    answer
        .recv_blocking()
        .unwrap()
        .map_err(|error| error.to_string())
}

/// 300 x 150 pixels, all of one colour.
fn photo(colour: u8) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    let photo = image::RgbImage::from_pixel(300, 150, image::Rgb([colour; 3]));
    photo.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

#[test]
fn thumbnails_are_kept_and_found_again() {
    let tree = tree(&[("photo.png", &photo(200))]);
    let store = Tree::new(&[]);
    let previews = previews_with(Some(store.path()), |_, _| Place::Staying);
    let picture = thumbnail(&previews, &tree, "photo.png", 60).unwrap();
    assert_eq!(
        picture.size(),
        Size {
            width: 60,
            height: 30
        }
    );
    assert_eq!(picture.pixels()[..4], [200, 200, 200, 255]);

    let kept = std::fs::read_dir(store.at("normal")).unwrap();
    let kept = kept.last().unwrap().unwrap().path();
    // Another program made a darker one, which is now found.
    let file = std::fs::File::open(&kept).unwrap();
    let mut old = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .unwrap();
    let texts = old.info().uncompressed_latin1_text.clone();
    let mut pixels = vec![0; old.output_buffer_size().unwrap()];
    old.next_frame(&mut pixels).unwrap();
    // Windows replaces no file that is open.
    drop(old);
    for colour in &mut pixels {
        *colour = colour.saturating_sub(100);
    }
    let info = png::Info::with_size(128, 64);
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::with_info(&mut bytes, info).unwrap();
    encoder.set_color(png::ColorType::Rgba);
    for text in texts {
        encoder.add_text_chunk(text.keyword, text.text).unwrap();
    }
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();
    onyx_fs::own_file::save(&AbsPath::parse(&kept).unwrap(), &bytes).unwrap();
    let found = thumbnail(&previews, &tree, "photo.png", 60).unwrap();
    assert_eq!(found.pixels()[0], 100);

    // A broken one is made again.
    let start = &bytes[..bytes.len() - 60];
    onyx_fs::own_file::save(&AbsPath::parse(&kept).unwrap(), start).unwrap();
    let again = thumbnail(&previews, &tree, "photo.png", 60).unwrap();
    assert_eq!(again.pixels()[0], 200);
}

#[test]
fn nothing_is_left_behind_of_drives_that_go() {
    let tree = tree(&[("photo.png", &photo(200))]);
    let store = Tree::new(&[]);
    let previews = previews_with(Some(store.path()), |_, _| Place::Passing);
    assert!(thumbnail(&previews, &tree, "photo.png", 60).is_ok());
    assert_eq!(store.list(), Vec::<String>::new());

    let previews = previews_with(Some(store.path()), |_, _| Place::Slow);
    let far = PreviewError::FarAway.to_string();
    assert_eq!(thumbnail(&previews, &tree, "photo.png", 60), Err(far));
}
