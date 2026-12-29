//! [`Sealer`] and [`Opener`]: one direction of a connection through the meeting point.
//!
//! Each message is counted, and the count is not sent, only expected. So a message that is
//! left out, repeated or moved cannot be opened, and that ends the connection.

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};

/// Closes what is sent.
pub(crate) struct Sealer(Counted);

/// Opens what arrives.
pub(crate) struct Opener(Counted);

/// A key that never uses a number twice.
struct Counted {
    key: LessSafeKey,
    count: u64,
}

impl Counted {
    fn new(key: [u8; 32]) -> Self {
        let key = UnboundKey::new(&AES_256_GCM, &key).expect("it has 32 bytes");
        Self {
            key: LessSafeKey::new(key),
            count: 0,
        }
    }

    fn next(&mut self) -> Nonce {
        let mut nonce = [0; 12];
        nonce[4..].copy_from_slice(&self.count.to_be_bytes());
        self.count += 1;
        Nonce::assume_unique_for_key(nonce)
    }
}

impl Sealer {
    pub(super) fn new(key: [u8; 32]) -> Self {
        Self(Counted::new(key))
    }

    pub(crate) fn seal(&mut self, open: &[u8]) -> Vec<u8> {
        let mut data = open.to_vec();
        let nonce = self.0.next();
        let sealed = (self.0.key).seal_in_place_append_tag(nonce, Aad::empty(), &mut data);
        sealed.expect("messages are far below the limit");
        data
    }
}

impl Opener {
    pub(super) fn new(key: [u8; 32]) -> Self {
        Self(Counted::new(key))
    }

    /// Opens it in its place. `None` if it is not the next one of the other side, and then the
    /// connection is of no use any more.
    pub(crate) fn open<'a>(&mut self, sealed: &'a mut [u8]) -> Option<&'a [u8]> {
        let nonce = self.0.next();
        let open = self.0.key.open_in_place(nonce, Aad::empty(), sealed);
        open.ok().map(|it| &*it)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_cannot_be_changed_repeated_or_left_out() {
        let key = [7; 32];
        let mut sealer = Sealer::new(key);
        let [first, second] = [sealer.seal(b"next"), sealer.seal(b"next")];
        assert_ne!(first, second);
        let mut opener = Opener::new(key);
        assert!(opener.open(&mut first.clone()).is_some());
        assert!(opener.open(&mut first.clone()).is_none(), "repeated");
        assert!(
            Opener::new(key).open(&mut second.clone()).is_none(),
            "left out"
        );
        let mut changed = first;
        changed[0] ^= 1;
        assert!(Opener::new(key).open(&mut changed).is_none(), "changed");
    }
}
