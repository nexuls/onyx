//! [`Package`]: what is in the archive that a newer office document is. Only for the helper,
//! as the archive may be broken or hostile.

use std::fs::File;
use std::io::{BufReader, Cursor, Read as _};

use image::ImageFormat;
use zip::ZipArchive;

use super::kind::PACKAGE;
use crate::decode::{MOST_BYTES, decode_bytes};
use crate::picture::{Decoded, Side, Unreadable};

/// Where the programs keep a small picture of the first page.
const PICTURES: [&str; 4] = [
    "Thumbnails/thumbnail.png",
    "docProps/thumbnail.jpeg",
    "docProps/thumbnail.jpg",
    "docProps/thumbnail.png",
];

/// An open document.
pub(super) struct Package(ZipArchive<BufReader<File>>);

impl Package {
    pub(super) fn open(file: File) -> Result<Self, Unreadable> {
        let archive = ZipArchive::new(BufReader::new(file));
        archive.map(Self).map_err(|_| Unreadable::Broken)
    }

    /// One of its files. What it says of its length plays no part.
    pub(super) fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        let file = self.0.by_name(name).ok()?;
        let mut content = Vec::new();
        file.take(MOST_BYTES + 1).read_to_end(&mut content).ok()?;
        (content.len() as u64 <= MOST_BYTES).then_some(content)
    }

    pub(super) fn text(&mut self, name: &str) -> Option<String> {
        String::from_utf8(self.read(name)?).ok()
    }
}

/// Whether a file with these first bytes may be one.
pub(crate) fn is_package(start: &[u8]) -> bool {
    start.starts_with(PACKAGE)
}

/// The small picture that a document brings along. Many have none.
pub(crate) fn thumbnail(file: File, side: Side) -> Result<Decoded, Unreadable> {
    let mut package = Package::open(file)?;
    let content = PICTURES.iter().find_map(|name| package.read(name));
    let content = content.ok_or(Unreadable::Unknown)?;
    match image::guess_format(&content) {
        Ok(format @ (ImageFormat::Png | ImageFormat::Jpeg)) => {
            decode_bytes(Cursor::new(content), format, side)
        }
        _ => Err(Unreadable::Unknown),
    }
}
