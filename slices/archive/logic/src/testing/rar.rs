//! RARs for tests, with the same things in them as [`super::things`].

use rars::{ArchiveVersion, Builder, Timestamp};

use super::{LINK, NOON, things};

/// How a RAR is made.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rar {
    pub(crate) version: ArchiveVersion,
    /// Files are packed together.
    pub(crate) solid: bool,
    pub(crate) password: Option<(&'static str, super::Hidden)>,
}

impl Rar {
    pub(crate) const NEW: Self = Self {
        version: ArchiveVersion::Rar50,
        solid: false,
        password: None,
    };

    pub(crate) const OLD: Self = Self {
        version: ArchiveVersion::Rar40,
        ..Self::NEW
    };

    /// One with nothing in it yet.
    pub(crate) fn empty(self) -> Builder {
        let password = self.password.map(|(text, _)| text.as_bytes().to_vec());
        let hides_names = matches!(self.password, Some((_, super::Hidden::NamesToo)));
        Builder::new(self.version)
            .solid(self.solid)
            .password(password)
            .header_encryption(hides_names)
    }

    pub(crate) fn full(self) -> Builder {
        let mut rar = self.empty();
        let noon = Timestamp::from_unix_seconds(i64::try_from(NOON).unwrap());
        for (name, content, mode) in things() {
            let name = name.trim_end_matches('/').as_bytes().to_vec();
            match content {
                Some(content) => rar.add_bytes(name, content, Some(noon), Some(0o10_0000 | mode)),
                None => rar.add_directory(name, Some(noon), Some(mode)),
            }
            .unwrap();
        }
        let (name, target) = (LINK.0.into(), LINK.1.into());
        rar.add_unix_symlink(name, target, false, Some(noon), Some(0o777))
            .unwrap();
        rar
    }

    pub(crate) fn bytes(self) -> Vec<u8> {
        self.full().to_bytes().unwrap()
    }
}
