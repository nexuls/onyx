//! [`Site`]: a page on this computer, and which files it may use.
//!
//! A page from the disk has to get its styles, scripts, pictures and data, and nothing else.
//! So it is shown under an address of its own, as on a small server, and each request ends
//! here. It may use what is in one folder. Links out of that folder are followed first and
//! refused then, and so are hidden files, since a page could send a `.env` to anybody.

use std::fs::File;
use std::io::{self, Read, Seek as _, SeekFrom};
use std::path::{Component, Path, PathBuf};

use onyx_core::{percent_decode, percent_encode};
use serde::{Deserialize, Serialize};

use super::is_hidden;

/// Nothing larger is given at once. Films ask for pieces.
const LARGEST: u64 = 64 << 20;

/// A page and the folder it belongs to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    /// Percent encoded, since names may not be text. The same for `page`.
    folder: String,
    /// From the folder on, with what may follow `#` or `?`.
    page: String,
    /// Whether the folder holds unrelated things, as Downloads does.
    only_parts: bool,
}

/// Why a page does not get a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denied {
    /// It is not there.
    Missing,
    /// It is, but the page has no business with it.
    Forbidden,
}

/// A file, or a piece of one, for a page.
#[derive(Debug, PartialEq, Eq)]
pub struct Piece {
    /// What is in it, as the web says it.
    pub kind: &'static str,
    /// The bytes.
    pub bytes: Vec<u8>,
    /// Its first byte and the length of the file, if only a piece was asked for.
    pub part: Option<(u64, u64)>,
}

impl Site {
    /// The page, which may use everything in `folder` but hidden files. `None` if it is not
    /// in there.
    #[must_use]
    pub fn in_folder(page: &Path, folder: &Path) -> Option<Self> {
        let inside = page.strip_prefix(folder).ok()?;
        Some(Self {
            folder: percent_encode(folder),
            page: percent_encode(&slashed(inside)?),
            only_parts: false,
        })
    }

    /// The page beside unrelated files. It may use only what pages are made of.
    #[must_use]
    pub fn among_others(page: &Path) -> Option<Self> {
        let mut site = Self::in_folder(page, page.parent()?)?;
        site.only_parts = true;
        Some(site)
    }

    /// The file of the page.
    #[must_use]
    pub fn file(&self) -> Option<PathBuf> {
        let plain = self.page.split(['?', '#']).next()?;
        Some(self.root()?.join(percent_decode(plain)?))
    }

    /// The same folder, but another page in it, with the way as it is in an address.
    pub(super) fn at(&self, way: &str) -> Self {
        Self {
            page: way.trim_start_matches('/').to_owned(),
            ..self.clone()
        }
    }

    /// The way to the page as it is in an address, with a slash before it.
    pub(super) fn way(&self) -> String {
        format!("/{}", self.page)
    }

    /// Whether both allow the same.
    pub(super) fn is_beside(&self, other: &Self) -> bool {
        self.folder == other.folder && self.only_parts == other.only_parts
    }

    /// Whether the page may use this file, going by its place.
    #[must_use]
    pub fn holds(&self, file: &Path) -> bool {
        self.root().is_some_and(|root| file.starts_with(root))
    }

    fn root(&self) -> Option<PathBuf> {
        percent_decode(&self.folder)
    }

    /// Reads what a page asks for. `range` is the header of that name. Blocks.
    ///
    /// # Errors
    ///
    /// Says why the page does not get it.
    pub fn read(&self, way: &str, range: Option<&str>) -> Result<Piece, Denied> {
        let file = self.find(way).or_else(|denied| match denied {
            // What a build makes asks for `/assets`, and means the folder of the page.
            Denied::Missing => self.find(&self.beside_page(way)).map_err(|_| denied),
            Denied::Forbidden => Err(denied),
        })?;
        let kind = kind_of(&file);
        let opened = File::open(&file).map_err(|_| Denied::Missing)?;
        let length = opened.metadata().map_err(|_| Denied::Missing)?.len();
        read_piece(opened, length, range)
            .map(|(bytes, part)| Piece { kind, bytes, part })
            .map_err(|_| Denied::Missing)
    }

    /// The same way, but from the folder of the page on.
    fn beside_page(&self, way: &str) -> String {
        let page = self.page.split(['?', '#']).next().unwrap_or_default();
        let folder = page.rsplit_once('/').map_or("", |(folder, _)| folder);
        format!("{folder}/{}", way.trim_start_matches('/'))
    }

    fn find(&self, way: &str) -> Result<PathBuf, Denied> {
        let way = way.split(['?', '#']).next().unwrap_or_default();
        let way = percent_decode(way.trim_start_matches('/')).ok_or(Denied::Missing)?;
        let root = self.root().ok_or(Denied::Missing)?;
        let root = root.canonicalize().map_err(|_| Denied::Missing)?;
        // A way such as `/etc/passwd` would replace the folder if it was joined.
        if way.is_absolute() {
            return Err(Denied::Forbidden);
        }
        let found = root.join(way).canonicalize();
        let mut found = found.map_err(|_| Denied::Missing)?;
        // All links are resolved now, so this is where it really is.
        let inside = found.strip_prefix(&root).map_err(|_| Denied::Forbidden)?;
        let is_open = |part: Component<'_>| match part {
            Component::Normal(name) => !is_hidden(name) || name == ".well-known",
            Component::CurDir
            | Component::ParentDir
            | Component::RootDir
            | Component::Prefix(_) => false,
        };
        if !inside.components().all(is_open) {
            return Err(Denied::Forbidden);
        }
        if found.is_dir() {
            // May itself be a link, so it goes the same way.
            let inside = percent_encode(&slashed(inside).ok_or(Denied::Missing)?);
            found.push("index.html");
            return if found.is_file() {
                self.find(&format!("{inside}/index.html"))
            } else {
                Err(Denied::Missing)
            };
        }
        // Reading a pipe or a device might never end.
        if !found.is_file() {
            return Err(Denied::Forbidden);
        }
        if self.only_parts && !is_part(kind_of(&found)) {
            return Err(Denied::Forbidden);
        }
        Ok(found)
    }
}

fn slashed(path: &Path) -> Option<PathBuf> {
    if cfg!(windows) {
        Some(path.to_str()?.replace('\\', "/").into())
    } else {
        Some(path.to_owned())
    }
}

/// Bytes, and the first byte and the length of the file if they are only a part of it.
type Bytes = (Vec<u8>, Option<(u64, u64)>);

fn read_piece(mut file: File, length: u64, range: Option<&str>) -> io::Result<Bytes> {
    let wanted = range.and_then(|range| bounds(range, length));
    let (first, count) = wanted.unwrap_or((0, length));
    let most = count.min(LARGEST);
    if wanted.is_none() && count > LARGEST {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    file.seek(SeekFrom::Start(first))?;
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes)?;
    Ok((bytes, wanted.map(|(first, _)| (first, length))))
}

/// The first byte and how many, of `bytes=5-9`, `bytes=5-` or `bytes=-5`.
fn bounds(range: &str, length: u64) -> Option<(u64, u64)> {
    let (first, last) = range.strip_prefix("bytes=")?.split_once('-')?;
    let end = length.checked_sub(1)?;
    let (first, last) = if first.is_empty() {
        (length.saturating_sub(last.parse().ok()?), end)
    } else {
        (first.parse().ok()?, last.parse().unwrap_or(end).min(end))
    };
    (first <= last).then(|| (first, last - first + 1))
}

/// What is in a file, by the end of its name. Scripts do not run with a wrong one.
fn kind_of(file: &Path) -> &'static str {
    let ending = file.extension().and_then(|it| it.to_str());
    match ending.unwrap_or_default().to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html",
        "xhtml" | "xht" => "application/xhtml+xml",
        "css" => "text/css",
        "js" | "mjs" | "cjs" => "text/javascript",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "wasm" => "application/wasm",
        "xml" => "text/xml",
        "txt" | "md" | "csv" | "ts" | "tsx" | "jsx" | "vtt" => "text/plain",
        "svg" => "image/svg+xml",
        "png" | "apng" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

/// Whether a page is made of this, in contrast to what it would only read.
fn is_part(kind: &str) -> bool {
    let (group, name) = kind.split_once('/').unwrap_or_default();
    matches!(group, "image" | "font" | "video" | "audio")
        || matches!(name, "html" | "xhtml+xml" | "css" | "javascript" | "wasm")
}

#[cfg(test)]
mod tests;
