//! [`Greeting`]: how a host and one guest agree on keys that nobody else has.

use aws_lc_rs::agreement::{self, ECDH_P256, PrivateKey, UnparsedPublicKey};
use aws_lc_rs::hkdf;

use super::{Keys, Opener, Sealer, expand};

/// In bytes, as browsers write it.
const PUBLIC_KEY: usize = 65;

/// Half of a connection. The public key goes to the other side in the open, which is safe: it
/// leads nowhere without the code.
pub(crate) struct Greeting {
    private: PrivateKey,
    public: [u8; PUBLIC_KEY],
}

/// On which side of the connection this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Host,
    #[cfg_attr(not(test), expect(dead_code, reason = "Onyx as a guest is task 6"))]
    Guest,
}

impl Greeting {
    /// Makes a new pair of keys, for one connection only.
    pub(crate) fn new() -> Self {
        let private = PrivateKey::generate(&ECDH_P256).expect("the system has random numbers");
        let public = private.compute_public_key().expect("it was just made");
        let public = public
            .as_ref()
            .try_into()
            .expect("P-256 has keys of 65 bytes");
        Self { private, public }
    }

    /// What the other side needs.
    pub(crate) const fn public(&self) -> &[u8; PUBLIC_KEY] {
        &self.public
    }

    /// Agrees with the other side. `None` if theirs is no key. If they had another code, this
    /// is not noticed here, but nothing they send can be opened.
    pub(crate) fn agree(self, side: Side, theirs: &[u8], keys: &Keys) -> Option<(Sealer, Opener)> {
        let both = match side {
            Side::Host => [theirs, &self.public].concat(),
            Side::Guest => [&self.public, theirs].concat(),
        };
        let theirs = UnparsedPublicKey::new(&ECDH_P256, theirs);
        let (guest, host) = agreement::agree(&self.private, theirs, (), |shared| {
            let secret = [shared, &keys.door].concat();
            let mixed = hkdf::Salt::new(hkdf::HKDF_SHA256, &both).extract(&secret);
            Ok((expand(&mixed, b"guest"), expand(&mixed, b"host")))
        })
        .ok()?;
        Some(match side {
            Side::Host => (Sealer::new(host), Opener::new(guest)),
            Side::Guest => (Sealer::new(guest), Opener::new(host)),
        })
    }
}

#[cfg(test)]
mod tests {
    use onyx_talk::Code;

    use super::*;

    fn keys(code: &str) -> Keys {
        Keys::of(&Code::parse(code).unwrap())
    }

    fn meet(host: &Keys, guest: &Keys) -> [(Sealer, Opener); 2] {
        let (ours, theirs) = (Greeting::new(), Greeting::new());
        let (host_key, guest_key) = (*ours.public(), *theirs.public());
        [
            ours.agree(Side::Host, &guest_key, host).unwrap(),
            theirs.agree(Side::Guest, &host_key, guest).unwrap(),
        ]
    }

    #[test]
    fn both_sides_understand_each_other() {
        let keys = keys("7K4M-Q2XP-9TRD");
        let [mut host, mut guest] = meet(&keys, &keys);
        assert_eq!(
            guest.1.open(&mut host.0.seal(b"welcome")),
            Some(&b"welcome"[..])
        );
        assert_eq!(
            host.1.open(&mut guest.0.seal(b"thanks")),
            Some(&b"thanks"[..])
        );
        // What comes back from the meeting point is not taken for the other side.
        assert_eq!(host.1.open(&mut host.0.seal(b"echo")), None);
    }

    #[test]
    fn another_code_opens_nothing() {
        let [mut host, mut guest] = meet(&keys("7K4M-Q2XP-9TRD"), &keys("7K4M-Q2XP-9TRE"));
        assert_eq!(guest.1.open(&mut host.0.seal(b"welcome")), None);
        assert_eq!(host.1.open(&mut guest.0.seal(b"join")), None);
    }

    #[test]
    fn what_is_no_key_is_refused() {
        let keys = keys("7K4M-Q2XP-9TRD");
        for theirs in [&[][..], &[4; PUBLIC_KEY], &[0; PUBLIC_KEY], &[4; 10]] {
            assert!(Greeting::new().agree(Side::Host, theirs, &keys).is_none());
        }
    }
}
