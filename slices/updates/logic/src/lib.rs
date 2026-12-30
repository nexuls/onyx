//! New versions of Onyx: finding them, loading them and putting them in place.
//!
//! A [`Source`] says where releases are and whose signature counts. It finds an [`Offer`],
//! loads it as a [`Download`], and that can take the place of the running copy. Nothing here
//! happens without being asked for, and nothing is used that was not signed with our key.
//!
//! Which files a release has is written in `.agents/guides/maintenance.md`.

mod download;
mod fetch;
mod installed;
mod offer;
mod settings;
mod signature;
mod source;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;
mod version;

pub use download::{Download, Restart};
pub use installed::Installed;
pub use offer::Offer;
pub use settings::Settings;
pub use signature::Key;
pub use source::Source;
pub use version::Version;

/// Why there is no update, although the user asked for one.
#[derive(Debug, thiserror::Error)]
pub enum Trouble {
    /// The program that loads files is missing.
    #[error("The program curl is missing")]
    NoCurl,
    /// No connection, or the server does not answer.
    #[error("The server could not be reached")]
    NoAnswer,
    /// Something else arrived than what we publish.
    #[error("The answer of the server makes no sense")]
    NoSense,
    /// Whoever made these files, it was not us, or they are damaged.
    #[error("The files do not have the signature of Onyx, so they were not used")]
    NotSigned,
    /// The user has stopped it.
    #[error("Stopped")]
    Stopped,
    /// This copy cannot be replaced by the user who runs it.
    #[error("Onyx cannot be replaced where it is: {0}")]
    NoAccess(std::io::Error),
    /// A file could not be written or read.
    #[error("The file could not be saved: {0}")]
    Disk(#[from] std::io::Error),
}
