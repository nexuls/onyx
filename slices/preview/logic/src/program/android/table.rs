//! `resources.arsc`: which file or value a resource is, for each kind of device.
//!
//! Only what icons need is read, and only when it is asked for: there may be hundreds of
//! thousands of entries, and an icon needs a handful.

use super::super::numbers::{place_at, u16_at, u32_at};
use super::chunks::{Chunk, STRINGS, Strings};
use super::xml::Value;

const TABLE: u16 = 0x0002;
const PACKAGE: u16 = 0x0200;
const ENTRIES: u16 = 0x0201;

/// Drawings are for screens of any density.
pub(super) const ANY: u16 = 0xfffe;

/// What a resource is for some devices.
#[derive(Clone, Debug)]
pub(super) struct Choice {
    /// Points per inch of the screens that it is for. Zero for the rest.
    pub(super) density: u16,
    /// The first version of Android that knows it.
    pub(super) version: u16,
    pub(super) value: Value,
}

#[derive(Default)]
pub(super) struct Table<'a> {
    strings: Strings<'a>,
    /// Each with its number.
    packages: Vec<(u32, Vec<Chunk<'a>>)>,
}

impl<'a> Table<'a> {
    /// Reads where the lists are. Without a table nothing is found.
    pub(super) fn parse(bytes: &'a [u8]) -> Self {
        let mut table = Self::default();
        let file = Chunk::first(bytes).filter(|it| it.kind == TABLE);
        for chunk in file.iter().flat_map(Chunk::inside) {
            match chunk.kind {
                STRINGS => table.strings = Strings::parse(&chunk).unwrap_or_default(),
                PACKAGE => {
                    let lists = chunk.inside().filter(|it| it.kind == ENTRIES);
                    let number = u32_at(chunk.bytes, 8).unwrap_or(0);
                    table.packages.push((number, lists.collect()));
                }
                _ => {}
            }
        }
        table
    }

    /// Everything that a resource can be, but not what is only for the night.
    pub(super) fn find(&self, resource: u32) -> Vec<Choice> {
        let [package, kind, ..] = resource.to_be_bytes();
        let packages = self.packages.iter();
        let lists = packages.filter(|(number, _)| *number == u32::from(package));
        let lists = lists.flat_map(|(_, lists)| lists);
        let lists = lists.filter(|list| list.bytes.get(8) == Some(&kind));
        lists
            .filter_map(|list| self.entry(list, (resource & 0xffff) as usize))
            .collect()
    }

    fn entry(&self, list: &Chunk<'_>, number: usize) -> Option<Choice> {
        const NIGHT: u8 = 0x20;
        const COMPLEX: u16 = 1;
        const COMPACT: u16 = 8;
        let bytes = list.bytes;
        let device = bytes.get(20..list.head)?;
        if device.get(29).is_some_and(|mode| mode & 0x30 == NIGHT) {
            return None;
        }
        let at = place_at(bytes, 16)?.checked_add(place(list, number)?)?;
        let entry = bytes.get(at..)?;
        let flags = u16_at(entry, 2)?;
        let (kind, data) = if flags & COMPACT != 0 {
            (flags.to_be_bytes()[0], u32_at(entry, 4)?)
        } else if flags & COMPLEX != 0 {
            return None;
        } else {
            let value = entry.get(u16_at(entry, 0)?.into()..)?;
            (*value.get(3)?, u32_at(value, 4)?)
        };
        Some(Choice {
            density: u16_at(device, 14)?,
            version: u16_at(device, 24).unwrap_or(0),
            value: Value::new(kind, data, &self.strings),
        })
    }
}

/// Where an entry lies among those of its list.
fn place(list: &Chunk<'_>, number: usize) -> Option<usize> {
    const SPARSE: u8 = 1;
    const SHORT: u8 = 2;
    const NONE: u16 = 0xffff;
    let (flags, count) = (*list.bytes.get(9)?, place_at(list.bytes, 12)?);
    let places = list.bytes.get(list.head..)?;
    if flags & SPARSE != 0 {
        // Only those that are there, each with its number.
        let mut places = places.as_chunks::<4>().0.iter().take(count);
        let place = places.find(|it| u16_at(*it, 0).map(usize::from) == Some(number))?;
        return Some(usize::from(u16_at(place, 2)?) * 4);
    }
    if number >= count {
        return None;
    }
    if flags & SHORT != 0 {
        let place = u16_at(places, number * 2).filter(|it| *it != NONE)?;
        return Some(usize::from(place) * 4);
    }
    place_at(places, number * 4).filter(|it| *it != u32::MAX as usize)
}
