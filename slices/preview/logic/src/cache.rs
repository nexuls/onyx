//! The small pictures that all programs of the desktop share.
//!
//! Follows the "Thumbnail Managing Standard" of freedesktop.org: a picture has the MD5 of
//! the file's address as its name, and says inside which file it shows and when that was
//! changed. So what another file manager has made is used here, and the other way round.

use std::fs::File;
use std::io::{Cursor, Read as _};
use std::time::{SystemTime, UNIX_EPOCH};

use md5::{Digest as _, Md5};
use onyx_core::{AbsPath, EntryName};
use onyx_fs::{open_file, own_file};

use crate::picture::{Picture, Side, Size};

/// The folders and the squares that their pictures fit into.
const SIZES: [(&str, u16); 4] = [
    ("normal", 128),
    ("large", 256),
    ("x-large", 512),
    ("xx-large", 1024),
];

/// The texts of a thumbnail stand at its beginning.
const START: u64 = 64 << 10;

/// Where the small pictures of one file are, or will be.
#[derive(Debug)]
pub(crate) struct Entry<'a> {
    folder: &'a AbsPath,
    address: String,
    /// In whole seconds, as the standard wants it.
    modified: String,
    name: EntryName,
}

impl<'a> Entry<'a> {
    /// Returns `None` for a file without a usable date, and for the thumbnails themselves.
    pub(crate) fn of(folder: &'a AbsPath, file: &AbsPath, modified: SystemTime) -> Option<Self> {
        if file.as_path().starts_with(folder.as_path()) {
            return None;
        }
        let modified = modified.duration_since(UNIX_EPOCH).ok()?.as_secs();
        let address = address(file);
        let digest = Md5::digest(address.as_bytes());
        let name: String = digest.iter().flat_map(|byte| digits(*byte)).collect();
        Some(Self {
            folder,
            address,
            modified: modified.to_string(),
            name: EntryName::parse(format!("{name}.png")).ok()?,
        })
    }

    /// Opens a picture that is large enough and shows the file as it is now.
    pub(crate) fn find(&self, side: Side) -> Option<File> {
        let mut large_enough = SIZES.iter().filter(|(_, pixels)| *pixels >= side.get());
        large_enough.find_map(|(folder, _)| {
            let file = open_file(&self.path(folder)?).ok()?;
            let mut start = Vec::new();
            (&file).take(START).read_to_end(&mut start).ok()?;
            let says = |key: &str, value: &str| text(&start, key) == Some(value.as_bytes());
            let fits = says("Thumb::URI", &self.address) && says("Thumb::MTime", &self.modified);
            fits.then_some(file)
        })
    }

    /// The size in which a picture is kept, if one is kept that is large enough.
    pub(crate) fn kept_size(side: Side) -> Option<Side> {
        let mut sizes = SIZES.iter().map(|(_, pixels)| Side::new(*pixels));
        sizes.find(|size| *size >= side)
    }

    /// Keeps a picture that was made in one of the sizes above.
    pub(crate) fn keep(&self, picture: &Picture, size: Side) -> std::io::Result<()> {
        let folder = SIZES.iter().find(|(_, pixels)| *pixels == size.get());
        let Some(path) = folder.and_then(|(folder, _)| self.path(folder)) else {
            return Ok(());
        };
        let bytes = self.write(picture).map_err(std::io::Error::other)?;
        own_file::save_cached(&path, &bytes)
    }

    fn path(&self, size: &str) -> Option<AbsPath> {
        let folder = self.folder.join(&EntryName::parse(size).ok()?);
        Some(folder.join(&self.name))
    }

    fn write(&self, picture: &Picture) -> Result<Vec<u8>, png::EncodingError> {
        let Size { width, height } = picture.size();
        let mut bytes = Cursor::new(Vec::new());
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        for (key, value) in [
            ("Thumb::URI", self.address.as_str()),
            ("Thumb::MTime", &self.modified),
            ("Software", "Onyx"),
        ] {
            encoder.add_text_chunk(key.into(), value.into())?;
        }
        let mut pixels = picture.pixels().to_vec();
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&pixels)?;
        writer.finish()?;
        Ok(bytes.into_inner())
    }
}

/// `file:///home/me/A%20file.jpg`. The same letters are left as they are as in `GLib`,
/// since another spelling would be another thumbnail.
fn address(file: &AbsPath) -> String {
    const PLAIN: &[u8] = b"-_.!~*'()/&=:@+$,";
    let mut address = "file://".to_owned();
    for byte in file.as_path().as_os_str().as_encoded_bytes() {
        if byte.is_ascii_alphanumeric() || PLAIN.contains(byte) {
            address.push(char::from(*byte));
        } else {
            address.push('%');
            address.extend(digits(*byte).map(|digit| digit.to_ascii_uppercase()));
        }
    }
    address
}

fn digits(byte: u8) -> [char; 2] {
    [byte >> 4, byte & 15].map(|half| char::from_digit(half.into(), 16).unwrap_or_default())
}

/// A text of a PNG that comes before its pixels. Nothing is decoded, so this is safe
/// with any content.
fn text<'a>(png: &'a [u8], key: &str) -> Option<&'a [u8]> {
    let mut rest = png.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    loop {
        let (length, after) = rest.split_first_chunk()?;
        let (kind, after) = after.split_first_chunk::<4>()?;
        let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
        let (content, after) = after.split_at_checked(length)?;
        if kind == b"IDAT" {
            return None;
        }
        let value = content.strip_prefix(key.as_bytes());
        if kind == b"tEXt"
            && let Some([0, value @ ..]) = value
        {
            return Some(value);
        }
        // Four bytes of a checksum.
        rest = after.get(4..)?;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use onyx_testkit::Tree;

    use super::*;

    #[cfg(unix)]
    fn path(path: &str) -> AbsPath {
        AbsPath::parse(path).unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn addresses_are_spelled_as_glib_does() {
        let file = path("/a !\"#$%&'()*+,-.09:;<=>?@AZ[\\]^_`az{|}~é");
        let expected = "file:///a%20!%22%23$%25&'()*+,-.09:%3B%3C=%3E%3F@AZ\
            %5B%5C%5D%5E_%60az%7B%7C%7D~%C3%A9";
        assert_eq!(address(&file), expected);
    }

    #[cfg(unix)]
    #[test]
    fn the_name_is_that_of_the_standard() {
        // The example in its text.
        let folder = path("/cache");
        let photo = path("/home/jens/photos/me.png");
        let entry = Entry::of(&folder, &photo, UNIX_EPOCH).unwrap();
        let expected = path("/cache/large/c6ee772d9e49320e97ec29a7eb5b1697.png");
        assert_eq!(entry.path("large"), Some(expected));
        assert!(Entry::of(&folder, &path("/cache/large/a.png"), UNIX_EPOCH).is_none());
    }

    #[test]
    fn only_a_picture_of_the_file_as_it_is_now_is_found() {
        let tree = Tree::new(&["file"]);
        let (folder, file) = (tree.path(), AbsPath::parse(tree.at("photo")).unwrap());
        // The file is not in the cache, although the folders are the same here.
        let cache = folder.join(&EntryName::parse("cache").unwrap());
        let then = UNIX_EPOCH + Duration::from_millis(5_700);
        let entry = Entry::of(&cache, &file, then).unwrap();
        let size = Size {
            width: 2,
            height: 1,
        };
        let picture = Picture::new(size, vec![1, 2, 3, 255, 5, 6, 7, 8]).unwrap();
        let (small, large) = (Side::new(100), Side::new(256));

        assert_eq!(Entry::kept_size(small), Some(Side::new(128)));
        assert_eq!(Entry::kept_size(Side::new(2000)), None);
        assert!(entry.find(small).is_none());
        entry.keep(&picture, large).unwrap();
        assert!(entry.find(small).is_some() && entry.find(large).is_some());
        assert!(entry.find(Side::new(257)).is_none());

        let later = then + Duration::from_secs(1);
        assert!(
            Entry::of(&cache, &file, later)
                .unwrap()
                .find(small)
                .is_none()
        );
    }

    #[test]
    fn texts_are_found_in_any_file_without_harm() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x03tEXta\0b1234\0\0\0\x03tEXtc\0d1234".to_vec();
        assert_eq!(text(&png, "a"), Some(b"b".as_slice()));
        assert_eq!(text(&png, "c"), Some(b"d".as_slice()));
        assert_eq!(text(&png, "d"), None);
        for length in 0..png.len() {
            let _ = text(&png[..length], "c");
        }
        // A piece that says it is longer than the file.
        png[8] = 0xff;
        assert_eq!(text(&png, "a"), None);
    }
}
