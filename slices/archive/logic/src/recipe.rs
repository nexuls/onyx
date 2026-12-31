//! [`Recipe`]: how a new archive is to be made.

use crate::Password;

/// A format for new archives, with what only it can do.
#[derive(Clone)]
pub enum Shape {
    /// Every system opens it without another program. Names can be seen even if there is a
    /// password.
    Zip {
        /// Locks the content of files.
        password: Option<Password>,
    },
    /// Usual on Linux: small, and quick to unpack.
    TarZstd,
    /// Older than the one before, and known to every Unix.
    TarGzip,
    /// The smallest, but slow to make.
    SevenZip {
        /// Locks everything, also the names.
        password: Option<Password>,
    },
}

/// How much time to spend on a small file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Strength {
    /// Little.
    Fast,
    /// What each format is usually made with.
    #[default]
    Normal,
    /// Several times as much, for what is sent or kept.
    Small,
}

/// All that has to be known to make an archive.
#[derive(Clone)]
pub struct Recipe {
    /// The format.
    pub shape: Shape,
    /// The time.
    pub strength: Strength,
}

impl Shape {
    /// What names of such files end with.
    #[must_use]
    pub const fn ending(&self) -> &'static str {
        match self {
            Self::Zip { .. } => ".zip",
            Self::TarZstd => ".tar.zst",
            Self::TarGzip => ".tar.gz",
            Self::SevenZip { .. } => ".7z",
        }
    }
}
