//! What the app asks, and how the helper says what it finds.
//!
//! Every message begins with one byte for its kind. What an entry is like comes as JSON,
//! but its name and target as they are, since they may be no text.

use serde::{Deserialize, Serialize};

use crate::choice::Only;
use crate::entry::Stamp;
use crate::{ArchivePath, Format, Trouble};

/// How much content comes in one message.
pub(crate) const PART: usize = 256 << 10;

/// The longest name, and the longest target of a link. Together they fit in a message.
pub(crate) const LONGEST_NAME: usize = 128 << 10;

/// What the app wants. It has no `Debug`, as a password has no place in a log.
#[derive(Serialize, Deserialize)]
pub(crate) struct Request {
    /// Whether the content is wanted, and not only the list.
    pub(crate) content: bool,
    pub(crate) password: Option<String>,
    /// How names are to be read, if the user has chosen that.
    pub(crate) encoding: Option<String>,
    /// What to call the file in an archive without names.
    pub(crate) alone: Vec<u8>,
    /// If not everything is wanted.
    pub(crate) only: Option<Only>,
}

impl Request {
    /// Whether an entry with this name is to be told. The app never hears of the others.
    pub(crate) fn wants(&self, name: &[u8]) -> bool {
        let Some(only) = &self.only else {
            return true;
        };
        ArchivePath::parse(name).is_ok_and(|path| only.takes(&path))
    }
}

/// What an archive is like. Comes first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Head {
    pub(crate) format: Format,
    /// How names were read, unless all are UTF-8.
    pub(crate) encoding: Option<String>,
}

/// What an entry is like, without its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Meta {
    pub(crate) what: What,
    pub(crate) modified: Option<Stamp>,
    pub(crate) mode: Option<u32>,
    pub(crate) locked: bool,
}

/// What an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum What {
    File(Option<u64>),
    Folder,
    /// The target follows the name.
    Link,
    /// The target is not known.
    BlindLink,
    /// The file that it is follows the name.
    SameAs,
    Special,
}

/// What the helper says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Message<'a> {
    Head(Head),
    /// If the content is wanted, that of a file follows, with an end.
    Entry(Meta, &'a [u8], &'a [u8]),
    Content(&'a [u8]),
    /// The content was complete, and its checksum right.
    Whole,
    /// The rest of the content cannot be read.
    Damaged,
    /// So many bytes of the archive were read.
    Read(u64),
    /// Nothing more can be read.
    Trouble(Trouble),
}

impl Message<'_> {
    /// Gives the parts of the message to `send`.
    pub(crate) fn send<T>(&self, send: impl FnOnce(&[&[u8]]) -> T) -> T {
        // Fails only for types that these have none of.
        let json = |result: serde_json::Result<Vec<u8>>| result.unwrap_or_default();
        match self {
            Self::Head(head) => send(&[b"H", &json(serde_json::to_vec(head))]),
            Self::Entry(meta, name, target) => {
                let meta = json(serde_json::to_vec(meta));
                let length = |part: &[u8]| u32::try_from(part.len()).unwrap_or(u32::MAX);
                let (first, second) = (length(&meta).to_le_bytes(), length(name).to_le_bytes());
                send(&[b"E", &first, &second, &meta, name, target])
            }
            Self::Content(part) => send(&[b"C", part]),
            Self::Whole => send(&[b"W"]),
            Self::Damaged => send(&[b"D"]),
            Self::Read(bytes) => send(&[b"R", &bytes.to_le_bytes()]),
            Self::Trouble(trouble) => send(&[b"T", &json(serde_json::to_vec(trouble))]),
        }
    }
}

impl<'a> Message<'a> {
    /// `None` if it makes no sense.
    pub(crate) fn parse(bytes: &'a [u8]) -> Option<Self> {
        let (kind, rest) = bytes.split_first()?;
        Some(match (kind, rest) {
            (b'H', head) => Self::Head(serde_json::from_slice(head).ok()?),
            (b'E', rest) => {
                let (meta, rest) = rest.split_first_chunk()?;
                let (name, rest) = rest.split_first_chunk()?;
                let length = |bytes: &[u8; 4]| usize::try_from(u32::from_le_bytes(*bytes)).ok();
                let (meta, rest) = rest.split_at_checked(length(meta)?)?;
                let (name, target) = rest.split_at_checked(length(name)?)?;
                Self::Entry(serde_json::from_slice(meta).ok()?, name, target)
            }
            (b'C', part) => Self::Content(part),
            (b'W', []) => Self::Whole,
            (b'D', []) => Self::Damaged,
            (b'R', bytes) => Self::Read(u64::from_le_bytes(bytes.try_into().ok()?)),
            (b'T', trouble) => Self::Trouble(serde_json::from_slice(trouble).ok()?),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::Packing;

    #[test]
    fn messages_survive_the_way() {
        let meta = Meta {
            what: What::Link,
            modified: Some(Stamp::Exact(-1)),
            mode: Some(0o755),
            locked: false,
        };
        for message in [
            Message::Head(Head {
                format: Format::Tar(Packing::Zstd),
                encoding: Some("GBK".into()),
            }),
            Message::Entry(meta, b"a\xff", b"../b"),
            Message::Content(b"abc"),
            Message::Whole,
            Message::Damaged,
            Message::Read(1 << 40),
            Message::Trouble(Trouble::Locked),
        ] {
            let bytes = message.send(|parts| parts.concat());
            assert_eq!(Message::parse(&bytes), Some(message));
        }
    }

    proptest! {
        #[test]
        fn nonsense_does_no_harm(bytes in prop::collection::vec(any::<u8>(), 0..64)) {
            let _ = Message::parse(&bytes);
            let _ = Message::parse(&[b"E", &bytes[..]].concat());
        }
    }
}
