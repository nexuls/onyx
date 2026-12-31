//! The icons of apps for Android. An APK is an archive whose manifest names the icon, and a
//! bundle is an archive with several APKs in it, mostly with a picture beside them.

use std::fs::File;
use std::io::{self, BufReader, Cursor, Read, Seek, SeekFrom};

use zip::{CompressionMethod, ZipArchive};

use super::{picture, read_all};
use crate::picture::{Decoded, Side, Unreadable};

mod apk;
mod attributes;
mod chunks;
mod drawing;
mod paint;
mod table;
mod xml;

const MANIFEST: &str = "AndroidManifest.xml";

/// The picture beside the APKs of a bundle.
const BESIDE: [&str; 2] = ["icon.png", "icon.jpg"];

/// `Unknown` if this archive has nothing to do with Android.
pub(crate) fn icon(file: File, side: Side) -> Result<Decoded, Unreadable> {
    let twin = file.try_clone().map_err(|_| Unreadable::Broken)?;
    let mut files = open(BufReader::new(file))?;
    if files.index_for_name(MANIFEST).is_some() {
        return apk::icon(&mut files, side);
    }
    let Some(main) = main_part(&mut files) else {
        return Err(Unreadable::Unknown);
    };
    for name in BESIDE {
        if let Some(content) = content(&mut files, name)
            && let Ok(found) = picture(content, side)
        {
            return Ok(found);
        }
    }
    let part = files.by_index(main).map_err(|_| Unreadable::Broken)?;
    if part.compression() == CompressionMethod::Stored
        && let Some(start) = part.data_start()
    {
        let within = Within {
            file: twin,
            start,
            length: part.size(),
            at: 0,
        };
        return apk::icon(&mut open(BufReader::new(within))?, side);
    }
    let content = read_all(part).ok_or(Unreadable::TooLarge)?;
    apk::icon(&mut open(Cursor::new(content))?, side)
}

fn open<R: Read + Seek>(file: R) -> Result<ZipArchive<R>, Unreadable> {
    ZipArchive::new(file).map_err(|_| Unreadable::Broken)
}

fn content<R: Read + Seek>(files: &mut ZipArchive<R>, name: &str) -> Option<Vec<u8>> {
    read_all(files.by_name(name).ok()?)
}

/// The APK with the app itself. The others have languages, or are for some devices only.
fn main_part(files: &mut ZipArchive<BufReader<File>>) -> Option<usize> {
    let apks = (0..files.len()).filter_map(|index| {
        let part = files.by_index_raw(index).ok()?;
        let name = part.name().ok()?.to_ascii_lowercase();
        let is_apk = name.strip_suffix(".apk").is_some() && part.is_file();
        let name = name.rsplit('/').next()?;
        let is_base = matches!(name, "base.apk" | "base-master.apk" | "universal.apk");
        let is_split = name.starts_with("config.") || name.starts_with("split_");
        is_apk.then_some(((is_base, !is_split, part.size()), index))
    });
    apks.max().map(|(_, index)| index)
}

/// A file that lies in another one as it is.
struct Within {
    file: File,
    start: u64,
    length: u64,
    at: u64,
}

impl Read for Within {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let start = self.start.saturating_add(self.at);
        self.file.seek(SeekFrom::Start(start))?;
        let left = self.length.saturating_sub(self.at);
        let read = (&self.file).take(left).read(buffer)?;
        self.at += read as u64;
        Ok(read)
    }
}

impl Seek for Within {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let to = match to {
            SeekFrom::Start(to) => Some(to),
            SeekFrom::End(by) => self.length.checked_add_signed(by),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
        };
        self.at = to.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

#[cfg(test)]
mod tests;
