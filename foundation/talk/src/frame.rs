//! [`Frame`]: what is sent at once between host and guest, whichever way it goes.
//!
//! The first byte tells what the rest is. Through the meeting point the whole frame is
//! sealed, and directly the connection seals it.

/// The longest one, with room to spare for the largest message of the host.
pub const LONGEST_FRAME: usize = 64 * 1024;

/// One thing that is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame<'a> {
    /// A [`crate::FromGuest`] or a [`crate::FromHost`].
    Words(&'a str),
    /// A [`crate::Piece`] of a picture.
    Piece(&'a [u8]),
    /// An offer or an answer for a direct connection, as SDP.
    Signal(&'a str),
    /// Asks for a [`Frame::Pong`] with the same number, to see whether anybody is there.
    Ping(u32),
    /// The answer.
    Pong(u32),
    /// So many pieces have arrived since the connection was made. The host sends more only
    /// when it hears that, so that no slow line is filled with pictures.
    Got(u32),
}

impl<'a> Frame<'a> {
    /// Reads what has arrived. `None` if it is none.
    #[must_use]
    pub fn read(data: &'a [u8]) -> Option<Self> {
        if data.len() > LONGEST_FRAME {
            return None;
        }
        let (kind, rest) = data.split_first()?;
        let text = || std::str::from_utf8(rest).ok();
        let number = || rest.try_into().ok().map(u32::from_be_bytes);
        Some(match kind {
            0 => Self::Words(text()?),
            1 => Self::Piece(rest),
            2 => Self::Signal(text()?),
            3 => Self::Ping(number()?),
            4 => Self::Pong(number()?),
            5 => Self::Got(number()?),
            _ => return None,
        })
    }

    /// As it is sent.
    #[must_use]
    pub fn write(&self) -> Vec<u8> {
        let number;
        let (kind, rest) = match self {
            Self::Words(text) => (0, text.as_bytes()),
            Self::Piece(data) => (1, *data),
            Self::Signal(text) => (2, text.as_bytes()),
            Self::Ping(it) => {
                number = it.to_be_bytes();
                (3, &number[..])
            }
            Self::Pong(it) => {
                number = it.to_be_bytes();
                (4, &number[..])
            }
            Self::Got(it) => {
                number = it.to_be_bytes();
                (5, &number[..])
            }
        };
        let mut all = Vec::with_capacity(1 + rest.len());
        all.push(kind);
        all.extend(rest);
        all
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn what_can_be_read_is_written_the_same(data: Vec<u8>) {
            if let Some(frame) = Frame::read(&data) {
                prop_assert_eq!(frame.write(), data);
            }
        }

        #[test]
        fn every_kind_is_read_as_it_was_written(text: String, data: Vec<u8>, number: u32) {
            let all = [
                Frame::Words(&text),
                Frame::Piece(&data),
                Frame::Signal(&text),
                Frame::Ping(number),
                Frame::Pong(number),
                Frame::Got(number),
            ];
            for frame in all {
                let written = frame.write();
                prop_assert_eq!(Frame::read(&written), Some(frame));
            }
        }
    }
}
