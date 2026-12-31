//! The icons that programs bring along (PRV-16). Only for the helper, as every one of these
//! files may be broken or hostile. Nothing in them is ever started.

use std::fs::File;
use std::io::{Cursor, Read, Seek, SeekFrom};

use onyx_core::AbsPath;

use crate::decode::{MOST_BYTES, decode_bytes, is_drawing, svg};
use crate::picture::{Decoded, Side, Unreadable};

pub(crate) mod android;
mod app_image;
mod numbers;
mod windows;

/// Whether the name of a file is that of a program with an icon. How large it is plays no
/// part, since only a little of it is read.
pub(crate) fn is_named_program(path: &AbsPath) -> bool {
    const ENDINGS: [&str; 6] = ["appimage", "apk", "xapk", "apks", "apkm", "exe"];
    let ending = path.as_path().extension();
    ending.is_some_and(|ending| ENDINGS.iter().any(|it| ending.eq_ignore_ascii_case(it)))
}

/// The icon, if the first bytes of the file are those of a program for Linux or Windows.
pub(crate) fn icon(file: &File, start: &[u8], side: Side) -> Option<Result<Decoded, Unreadable>> {
    let read: fn(File, Side) -> _ = if start.starts_with(b"\x7fELF") {
        app_image::icon
    } else if start.starts_with(b"MZ") {
        windows::icon
    } else {
        return None;
    };
    let file = file.try_clone().map_err(|_| Unreadable::Broken);
    Some(file.and_then(|file| read(file, side)))
}

/// A picture in one of the usual formats.
fn picture(content: Vec<u8>, side: Side) -> Result<Decoded, Unreadable> {
    match image::guess_format(&content) {
        Ok(format) => decode_bytes(Cursor::new(content), format, side),
        Err(_) if is_drawing(&content) => svg::read_bytes(&content, side),
        Err(_) => Err(Unreadable::Unknown),
    }
}

/// Everything that is left, unless it is far more than an icon can have.
fn read_all(from: impl Read) -> Option<Vec<u8>> {
    let mut content = Vec::new();
    from.take(MOST_BYTES + 1).read_to_end(&mut content).ok()?;
    (content.len() as u64 <= MOST_BYTES).then_some(content)
}

/// So many bytes from one place of a file.
fn read_at(mut file: &File, at: u64, length: usize) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(at)).ok()?;
    file.take(length as u64).read_to_end(&mut bytes).ok()?;
    (bytes.len() == length).then_some(bytes)
}

#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
