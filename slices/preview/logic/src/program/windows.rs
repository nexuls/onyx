//! The icon of a program for Windows. It lies among the resources, in pieces: a list of
//! sizes, and a picture for each.

use std::fs::File;

use super::numbers::{place_at, u16_at, u32_at};
use super::{picture, read_at};
use crate::picture::{Decoded, Side, Unreadable};

/// Kinds of resources.
const PICTURE: u32 = 3;
const LIST: u32 = 14;

/// More than any program has.
const MOST_SECTIONS: u16 = 96;
const MOST_ENTRIES: usize = 4096;
const MOST_BYTES: usize = 16 << 20;

#[expect(
    clippy::needless_pass_by_value,
    reason = "the same as for other programs"
)]
pub(super) fn icon(file: File, side: Side) -> Result<Decoded, Unreadable> {
    let resources = Resources::find(&file).ok_or(Unreadable::Unknown)?;
    let list = resources.first(LIST, None).ok_or(Unreadable::Unknown)?;
    let one = largest(&list).ok_or(Unreadable::Broken)?;
    let content = resources.first(PICTURE, Some(one.number.into()));
    picture(one.as_file(content.ok_or(Unreadable::Broken)?), side)
}

/// The part of a program with pictures and texts.
struct Resources {
    file: File,
    /// Where it begins in the file, and in memory once the program runs.
    at: u64,
    address: u32,
}

impl Resources {
    fn find(file: &File) -> Option<Self> {
        let new = u64::from(u32_at(&read_at(file, 0x3c, 4)?, 0)?);
        let head = read_at(file, new, 24)?;
        if !head.starts_with(b"PE\0\0") {
            return None;
        }
        let (sections, optional) = (u16_at(&head, 6)?, usize::from(u16_at(&head, 20)?));
        let options = read_at(file, new + 24, optional)?;
        // Before the list of parts, programs for 64 bits have more to say.
        let parts = match u16_at(&options, 0)? {
            0x10b => 96,
            0x20b => 112,
            _ => return None,
        };
        // The third part are the resources.
        let address = u32_at(&options, parts + 2 * 8).filter(|it| *it != 0)?;
        let count = usize::from(sections.min(MOST_SECTIONS));
        let table = read_at(file, new + 24 + optional as u64, count * 40)?;
        table.as_chunks::<40>().0.iter().find_map(|section| {
            let size = u32_at(section, 8)?.max(u32_at(section, 16)?);
            let begin = u32_at(section, 12)?;
            let inside = address.checked_sub(begin).filter(|it| *it < size)?;
            Some(Self {
                file: file.try_clone().ok()?,
                at: u64::from(u32_at(section, 20)?) + u64::from(inside),
                address,
            })
        })
    }

    /// The first resource of a kind, or the one with this number, in the first language.
    fn first(&self, kind: u32, number: Option<u32>) -> Option<Vec<u8>> {
        let names = self.below(0, Some(kind))?;
        let languages = self.below(names, number)?;
        let data = self.entry(languages, None)?;
        // This one leads to the content, and no further.
        let data = read_at(&self.file, self.at + u64::from(data), 8)?;
        let inside = u32_at(&data, 0)?.checked_sub(self.address)?;
        let size = place_at(&data, 4).filter(|size| *size <= MOST_BYTES)?;
        read_at(&self.file, self.at + u64::from(inside), size)
    }

    /// The folder that an entry of a folder leads to.
    fn below(&self, folder: u32, number: Option<u32>) -> Option<u32> {
        const FOLDER: u32 = 1 << 31;
        let entry = self.entry(folder, number)?;
        (entry & FOLDER != 0).then_some(entry & !FOLDER)
    }

    fn entry(&self, folder: u32, number: Option<u32>) -> Option<u32> {
        let at = self.at + u64::from(folder);
        let head = read_at(&self.file, at, 16)?;
        let count = usize::from(u16_at(&head, 12)?) + usize::from(u16_at(&head, 14)?);
        let entries = read_at(&self.file, at + 16, count.min(MOST_ENTRIES) * 8)?;
        let mut entries = entries.as_chunks::<8>().0.iter();
        let is_it = |entry: &&[u8; 8]| number.is_none() || u32_at(*entry, 0) == number;
        u32_at(entries.find(is_it)?, 4)
    }
}

/// One size of the icon, as the list says it.
struct One {
    /// Of an icon file, without the place of the picture.
    head: [u8; 12],
    number: u16,
}

fn largest(list: &[u8]) -> Option<One> {
    let count = usize::from(u16_at(list, 4)?);
    let entries = list.get(6..)?.as_chunks::<14>().0.iter().take(count);
    let best = entries.max_by_key(|entry| {
        // Zero stands for 256.
        let width = entry[0].wrapping_sub(1);
        (width, u16_at(*entry, 6))
    })?;
    Some(One {
        head: *best.first_chunk()?,
        number: u16_at(best, 12)?,
    })
}

impl One {
    /// The same as a file with only this icon, which can be read like any other.
    fn as_file(&self, content: Vec<u8>) -> Vec<u8> {
        const HEAD: u32 = 22;
        if content.starts_with(b"\x89PNG") {
            return content;
        }
        let mut file = vec![0, 0, 1, 0, 1, 0];
        file.extend(&self.head[..8]);
        file.extend(u32::try_from(content.len()).unwrap_or(0).to_le_bytes());
        file.extend(HEAD.to_le_bytes());
        file.extend(content);
        file
    }
}
