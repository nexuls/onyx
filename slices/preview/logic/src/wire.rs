//! How a request and its answer look between the app and a helper.
//!
//! The app does not trust the answer: a hostile file may have taken over the helper.

use onyx_platform::confined::Reply;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::picture::{Decoded, Picture, Side, Size, Unreadable};

/// The most bytes of a picture that fits into the largest square.
pub(crate) const MOST: u64 = {
    let side = Side::LARGEST.0 as u64;
    side * side * 4
};

/// What a helper is asked for, about the file that comes along.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Request {
    /// The picture of any file that has one, to fit into a square.
    Picture(u16),
    /// What is known of a document as a whole.
    Contents(DocumentKey),
    /// The text on a page.
    Words(DocumentKey, usize),
    /// All sheets of a spreadsheet.
    Table,
    /// The text of an office program, as one long page.
    Prose,
    /// The picture with this name in an office document, to fit into a square.
    Inside(String, u16),
    /// What the speaker wrote below each slide of an office document.
    Notes,
    /// A part of a page.
    Part(DocumentKey, usize, PagePart),
}

/// Tells one document from another, so that a helper need not open it again.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DocumentKey {
    /// Different for every document that the app opens.
    pub(crate) number: u64,
    pub(crate) password: String,
}

impl std::fmt::Debug for DocumentKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The password has no place in a log.
        write!(f, "document {}", self.number)
    }
}

/// A rectangle of a page that was drawn in some scale, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PagePart {
    /// Pixels for each point of the page.
    pub scale: f32,
    /// How far it begins from the left edge of the page.
    pub left: u32,
    /// How far it begins below the upper edge.
    pub top: u32,
    /// How wide it is.
    pub width: u16,
    /// How high it is.
    pub height: u16,
}

impl Request {
    pub(crate) fn picture(side: Side) -> Self {
        Self::Picture(side.get())
    }

    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        // Fails only for types that this has none of.
        serde_json::to_vec(self).unwrap_or_default()
    }

    pub(crate) fn parse(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
}

/// Says that the body is no picture, but for example a [`Contents`](crate::Contents).
const WRITTEN: u8 = 9;

pub(crate) fn reply_written(result: Result<impl Serialize, Unreadable>) -> Reply {
    let written = result.map(|it| serde_json::to_vec(&it));
    match written {
        Ok(Ok(body)) => Reply {
            head: vec![WRITTEN],
            body,
        },
        Ok(Err(_)) => reply(Err(Unreadable::Broken)),
        Err(reason) => reply(Err(reason)),
    }
}

/// The content still has to be checked.
pub(crate) fn parse_written<T: DeserializeOwned>(reply: &Reply) -> Result<T, Unreadable> {
    match *reply.head {
        [WRITTEN] => serde_json::from_slice(&reply.body).map_err(|_| Unreadable::Harmful),
        [code] => Err(reason(code)),
        _ => Err(Unreadable::Harmful),
    }
}

const fn reason(code: u8) -> Unreadable {
    match code {
        0 => Unreadable::Unknown,
        1 => Unreadable::Broken,
        2 => Unreadable::TooLarge,
        3 => Unreadable::Locked,
        _ => Unreadable::Harmful,
    }
}

pub(crate) fn reply(result: Result<Decoded, Unreadable>) -> Reply {
    let failed = |code| Reply {
        head: vec![code],
        body: Vec::new(),
    };
    match result {
        Ok(Decoded { picture, original }) => {
            let size = picture.size();
            let numbers = [size.width, size.height, original.width, original.height];
            let head = numbers.into_iter().flat_map(u32::to_le_bytes).collect();
            Reply {
                head,
                body: picture.into_pixels(),
            }
        }
        Err(Unreadable::Unknown) => failed(0),
        Err(Unreadable::TooLarge) => failed(2),
        Err(Unreadable::Locked) => failed(3),
        // The last two are for the app to find out.
        Err(Unreadable::Broken | Unreadable::Harmful | Unreadable::TooSlow) => failed(1),
    }
}

pub(crate) fn parse_reply(reply: Reply, side: Side) -> Result<Decoded, Unreadable> {
    match *reply.head {
        [code] => Err(reason(code)),
        _ => parse_picture(reply, side).ok_or(Unreadable::Harmful),
    }
}

fn parse_picture(reply: Reply, side: Side) -> Option<Decoded> {
    let (numbers, []) = reply.head.as_chunks::<4>() else {
        return None;
    };
    let [width, height, full_width, full_height] = *numbers else {
        return None;
    };
    let [picture, original] = [[width, height], [full_width, full_height]].map(|it| {
        let [width, height] = it.map(u32::from_le_bytes);
        Size { width, height }
    });
    if picture.width.max(picture.height) > u32::from(side.get()) {
        return None;
    }
    let picture = Picture::new(picture, reply.body)?;
    Some(Decoded { picture, original })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: Side = Side::LARGEST;

    fn decoded() -> Decoded {
        let picture = Picture::new(
            Size {
                width: 1,
                height: 2,
            },
            (0..8).collect(),
        )
        .unwrap();
        Decoded {
            picture,
            original: Size {
                width: 100,
                height: 200,
            },
        }
    }

    #[test]
    fn requests_and_answers_survive_the_way() {
        let request = Request::picture(Side::new(300));
        assert_eq!(Request::parse(&request.to_bytes()), Some(request));
        assert_eq!(Request::parse(b"abc"), None);
        for result in [
            Ok(decoded()),
            Err(Unreadable::Unknown),
            Err(Unreadable::Broken),
            Err(Unreadable::TooLarge),
            Err(Unreadable::Locked),
        ] {
            assert_eq!(parse_reply(reply(result.clone()), SIDE), result);
        }
    }

    #[test]
    fn a_helper_that_was_taken_over_cannot_fool_the_app() {
        let good = reply(Ok(decoded()));
        assert_eq!(
            parse_reply(good.clone(), Side::new(1)),
            Err(Unreadable::Harmful)
        );
        let mut long = good.clone();
        long.body.push(0);
        let mut strange = good.clone();
        strange.head.push(0);
        let mut huge = good.clone();
        huge.head[..8].fill(0xff);
        let empty = Reply {
            head: Vec::new(),
            body: Vec::new(),
        };
        for bad in [long, strange, huge, empty] {
            assert_eq!(parse_written::<u8>(&bad), Err(Unreadable::Harmful));
            assert_eq!(parse_reply(bad, SIDE), Err(Unreadable::Harmful));
        }
    }
}
