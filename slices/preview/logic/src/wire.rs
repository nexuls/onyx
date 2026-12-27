//! How a request and its answer look between the app and a helper.
//!
//! The app does not trust the answer: a hostile file may have taken over the helper.

use onyx_platform::confined::Reply;

use crate::picture::{Decoded, Picture, Side, Size, Unreadable};

/// The most bytes of a picture that fits into the largest square.
pub(crate) const MOST: u64 = {
    let side = Side::LARGEST.0 as u64;
    side * side * 4
};

pub(crate) fn request(side: Side) -> [u8; 2] {
    side.get().to_le_bytes()
}

pub(crate) fn parse_request(bytes: &[u8]) -> Option<Side> {
    bytes.try_into().ok().map(u16::from_le_bytes).map(Side::new)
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
        // The last two are for the app to find out.
        Err(Unreadable::Broken | Unreadable::Harmful | Unreadable::TooSlow) => failed(1),
    }
}

pub(crate) fn parse_reply(reply: Reply, side: Side) -> Result<Decoded, Unreadable> {
    match *reply.head {
        [0] => Err(Unreadable::Unknown),
        [1] => Err(Unreadable::Broken),
        [2] => Err(Unreadable::TooLarge),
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
        assert_eq!(
            parse_request(&request(Side::new(300))),
            Some(Side::new(300))
        );
        assert_eq!(parse_request(b"abc"), None);
        for result in [
            Ok(decoded()),
            Err(Unreadable::Unknown),
            Err(Unreadable::Broken),
            Err(Unreadable::TooLarge),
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
            assert_eq!(parse_reply(bad, SIDE), Err(Unreadable::Harmful));
        }
    }
}
