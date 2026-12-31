//! What all files of Android's resources are made of: [`Chunk`]s, one after another or one
//! in another, with [`Strings`] that the others name by number.

use super::super::numbers::{place_at, u16_at, u32_at};

pub(super) const STRINGS: u16 = 0x0001;

/// A piece of a file that says what it is and how long.
pub(super) struct Chunk<'a> {
    pub(super) kind: u16,
    /// Where its content begins.
    pub(super) head: usize,
    pub(super) bytes: &'a [u8],
}

impl<'a> Chunk<'a> {
    /// The one at the beginning of these bytes.
    pub(super) fn first(bytes: &'a [u8]) -> Option<Self> {
        let (head, size) = (usize::from(u16_at(bytes, 2)?), place_at(bytes, 4)?);
        let bytes = bytes.get(..size)?;
        (head >= 8 && head <= size).then_some(Self {
            kind: u16_at(bytes, 0)?,
            head,
            bytes,
        })
    }

    /// Those in this one. What is broken ends them.
    pub(super) fn inside(&self) -> impl Iterator<Item = Self> + use<'a> {
        let mut rest = self.bytes.get(self.head..).unwrap_or_default();
        std::iter::from_fn(move || {
            let next = Self::first(rest)?;
            rest = &rest[next.bytes.len()..];
            Some(next)
        })
    }
}

/// Texts by their number. They are read when somebody asks.
#[derive(Clone, Copy, Default)]
pub(super) struct Strings<'a> {
    offsets: &'a [u8],
    texts: &'a [u8],
    is_utf8: bool,
}

impl<'a> Strings<'a> {
    pub(super) fn parse(chunk: &Chunk<'a>) -> Option<Self> {
        const UTF8: u32 = 1 << 8;
        let bytes = chunk.bytes;
        let count = place_at(bytes, 8)?;
        let offsets = bytes.get(chunk.head..)?.get(..count.checked_mul(4)?)?;
        Some(Self {
            offsets,
            texts: bytes.get(place_at(bytes, 20)?..)?,
            is_utf8: u32_at(bytes, 16)? & UTF8 != 0,
        })
    }

    pub(super) fn get(&self, number: u32) -> Option<String> {
        let number = usize::try_from(number).ok()?;
        let text = self
            .texts
            .get(place_at(self.offsets, number.checked_mul(4)?)?..)?;
        if self.is_utf8 {
            // How many letters, and then how many bytes.
            let (_, rest) = short_length(text)?;
            let (bytes, rest) = short_length(rest)?;
            return Some(String::from_utf8_lossy(rest.get(..bytes)?).into_owned());
        }
        let units = text
            .as_chunks::<2>()
            .0
            .iter()
            .map(|it| u16::from_le_bytes(*it));
        let mut units = units;
        let mut length = usize::from(units.next()?);
        if length & 0x8000 != 0 {
            length = (length & 0x7fff) << 16 | usize::from(units.next()?);
        }
        let letters: Vec<_> = units.take(length).collect();
        Some(String::from_utf16_lossy(&letters))
    }
}

/// One byte, or two if it is long.
fn short_length(text: &[u8]) -> Option<(usize, &[u8])> {
    let (first, rest) = text.split_first()?;
    let first = usize::from(*first);
    if first & 0x80 == 0 {
        return Some((first, rest));
    }
    let (second, rest) = rest.split_first()?;
    Some(((first & 0x7f) << 8 | usize::from(*second), rest))
}
