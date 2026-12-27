//! [`Package`]: what is in the archive that a newer office document is. Only for the helper,
//! as the archive may be broken or hostile.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Cursor, Read as _};

use image::ImageFormat;
use roxmltree::Document;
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

/// What a part of a document names.
pub(crate) struct Link {
    /// What it is to the part, as a long address.
    pub(crate) kind: String,
    /// A file of the archive, or an address outside of it.
    pub(crate) target: String,
    pub(crate) is_outside: bool,
}

/// An open document.
pub(crate) struct Package(ZipArchive<BufReader<File>>);

impl Package {
    pub(crate) fn open(file: File) -> Result<Self, Unreadable> {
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

    pub(crate) fn text(&mut self, name: &str) -> Option<String> {
        String::from_utf8(self.read(name)?).ok()
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.0.index_for_name(name).is_some()
    }

    /// One of its pictures.
    pub(crate) fn picture(&mut self, name: &str, side: Side) -> Result<Decoded, Unreadable> {
        let content = self.read(name).ok_or(Unreadable::Broken)?;
        // Drawings of Windows, and those that need fonts, are left out.
        let format = image::guess_format(&content).map_err(|_| Unreadable::Unknown)?;
        decode_bytes(Cursor::new(content), format, side)
    }

    /// What a part of a document of Microsoft names, by the names that it uses for them.
    pub(crate) fn links(&mut self, part: &str) -> HashMap<String, Link> {
        let (folder, name) = part.rsplit_once('/').unwrap_or(("", part));
        let list = self.text(&format!("{folder}/_rels/{name}.rels"));
        let list = list.as_deref().and_then(|list| Document::parse(list).ok());
        let links = list
            .iter()
            .flat_map(Document::descendants)
            .filter_map(|it| {
                let target = it.attribute("Target")?;
                let is_outside = it.attribute("TargetMode") == Some("External");
                let link = Link {
                    kind: it.attribute("Type")?.to_owned(),
                    target: if is_outside {
                        target.to_owned()
                    } else {
                        beside(folder, target)
                    },
                    is_outside,
                };
                Some((it.attribute("Id")?.to_owned(), link))
            });
        links.collect()
    }
}

/// `../notesSlides/a.xml`, seen from `ppt/slides`.
fn beside(folder: &str, target: &str) -> String {
    if let Some(target) = target.strip_prefix('/') {
        return target.to_owned();
    }
    let mut parts: Vec<_> = folder.split('/').collect();
    for part in target.split('/') {
        match part {
            ".." => drop(parts.pop()),
            "." => {}
            part => parts.push(part),
        }
    }
    parts.join("/")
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
