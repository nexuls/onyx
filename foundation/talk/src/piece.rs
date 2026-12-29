//! [`Piece`]: a part of the picture of a slide.
//!
//! Pictures are cut, so that something more urgent can go between two parts, and since data
//! channels do not take large messages from everybody. A piece is binary: a short head in
//! the order of the network, and then the bytes.

use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

/// Bytes of a picture in one piece. All browsers can take that.
const LONGEST: usize = 16 * 1024 - HEAD;
const HEAD: usize = 13;
/// No picture is larger than about two megabytes.
const MOST: u16 = 128;
/// Pictures that are put together at the same time. The host sends one after the other.
const OPEN: usize = 8;

/// How much can be seen in a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Detail {
    /// For the grid.
    Small,
    /// For the slide itself.
    Full,
}

/// Which picture it is a part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    deck: u32,
    slide: u32,
    detail: Detail,
}

/// A part of a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece<'a> {
    key: Key,
    part: u16,
    /// Of at least one, and `part` is one of them.
    parts: u16,
    data: &'a [u8],
}

/// Cuts a picture into messages. `None` if it is empty or too large.
#[must_use]
pub fn cut(deck: u32, slide: u32, detail: Detail, picture: &[u8]) -> Option<Vec<Vec<u8>>> {
    let parts = u16::try_from(picture.len().div_ceil(LONGEST)).ok()?;
    if !(1..=MOST).contains(&parts) {
        return None;
    }
    let key = Key {
        deck,
        slide,
        detail,
    };
    let pieces = (0..parts).zip(picture.chunks(LONGEST));
    let pieces = pieces.map(|(part, data)| Piece {
        key,
        part,
        parts,
        data,
    });
    Some(pieces.map(|piece| piece.write()).collect())
}

impl<'a> Piece<'a> {
    fn write(&self) -> Vec<u8> {
        let mut all = Vec::with_capacity(HEAD + self.data.len());
        all.push(match self.key.detail {
            Detail::Small => 0,
            Detail::Full => 1,
        });
        all.extend(self.key.deck.to_be_bytes());
        all.extend(self.key.slide.to_be_bytes());
        all.extend(self.part.to_be_bytes());
        all.extend(self.parts.to_be_bytes());
        all.extend(self.data);
        all
    }

    /// Reads a message. `None` if it is not a piece.
    #[must_use]
    pub fn read(message: &'a [u8]) -> Option<Self> {
        let (detail, rest) = message.split_first()?;
        let (deck, rest) = rest.split_first_chunk()?;
        let (slide, rest) = rest.split_first_chunk()?;
        let (part, rest) = rest.split_first_chunk()?;
        let (parts, data) = rest.split_first_chunk()?;
        let detail = match detail {
            0 => Detail::Small,
            1 => Detail::Full,
            _ => return None,
        };
        let (part, parts) = (u16::from_be_bytes(*part), u16::from_be_bytes(*parts));
        // Only the last one may be shorter, so that no picture is made of nearly nothing.
        let is_last = part == parts.checked_sub(1)?;
        let fits = data.len() == LONGEST || (is_last && (1..LONGEST).contains(&data.len()));
        let key = Key {
            deck: u32::from_be_bytes(*deck),
            slide: u32::from_be_bytes(*slide),
            detail,
        };
        (part < parts && parts <= MOST && fits).then_some(Self {
            key,
            part,
            parts,
            data,
        })
    }
}

/// A picture that is complete, still packed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Whole {
    /// The state of the file.
    pub deck: u32,
    /// Counted from 0.
    pub slide: u32,
    /// How much can be seen in it.
    pub detail: Detail,
    /// As the host has packed it. It has to be opened with care.
    pub data: Vec<u8>,
}

/// Pictures of which parts are missing. It never holds more than a few.
#[derive(Debug, Default)]
pub struct Pieces(BTreeMap<Key, Vec<Vec<u8>>>);

impl Pieces {
    /// Takes one more piece, and gives the picture if that was the last one missing.
    pub fn take(&mut self, piece: &Piece<'_>) -> Option<Whole> {
        let Key {
            deck,
            slide,
            detail,
        } = piece.key;
        // What was begun for an older state of the file is never needed again.
        self.0.retain(|key, _| key.deck >= deck);
        if !self.0.contains_key(&piece.key) && self.0.len() >= OPEN {
            self.0.pop_first();
        }
        let parts = self.0.entry(piece.key).or_default();
        if parts.len() != usize::from(piece.parts) {
            // Either new, or cut in another way than before.
            *parts = vec![Vec::new(); piece.parts.into()];
        }
        parts[usize::from(piece.part)] = piece.data.to_vec();
        if parts.iter().any(Vec::is_empty) {
            return None;
        }
        let data = self.0.remove(&piece.key)?.concat();
        Some(Whole {
            deck,
            slide,
            detail,
            data,
        })
    }
}
