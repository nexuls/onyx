//! Mounts, unlocks and ejects drives, and finds those that are not mounted.
//!
//! On Linux `UDisks2` does it, which has the rights and asks for a password itself if
//! it needs one. Elsewhere the system mounts by itself. See decision 0012.

use std::fmt;
use std::sync::Arc;

use onyx_core::{AbsPath, Device, DormantVolume, Release, Volume};

#[cfg(target_os = "linux")]
mod udisks;

#[cfg(target_os = "linux")]
pub(crate) use udisks::Signals;

/// What opens an encrypted drive. It never appears in a log.
#[derive(Clone)]
pub struct Passphrase(String);

impl Passphrase {
    /// `None` without a single character, because no drive opens with that.
    #[must_use]
    pub fn parse(text: String) -> Option<Self> {
        (!text.is_empty()).then_some(Self(text))
    }

    /// For the service that unlocks, and for nobody else.
    #[must_use]
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Passphrase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Passphrase(hidden)")
    }
}

/// Why a drive stays as it is.
#[derive(Debug, thiserror::Error)]
pub enum DriveError {
    /// Nobody on this system can be asked.
    #[error("Onyx cannot do this on this system")]
    NotOffered,
    /// It was unplugged, or changed in the meantime.
    #[error("The drive is no longer there")]
    Gone,
    /// Something on it is open. Nothing is ever forced.
    #[error(
        "Something is still using it. Close the files and terminals that are open on it, and try again"
    )]
    Busy,
    /// The system does not let this user do it.
    #[error("You are not allowed to do this")]
    NotAllowed,
    /// The user closed the window of the system that asks for a password.
    #[error("It was cancelled")]
    Cancelled,
    /// The drive did not open with it.
    #[error("That is not the passphrase of this drive")]
    WrongPassphrase,
    /// In the words of the system.
    #[error("{0}")]
    Refused(String),
}

/// What can be done with drives. All methods may block, some until the user has
/// answered a question of the system.
pub trait DriveService: Send + Sync {
    /// Notes how each of the mounted volumes can be taken away, and lists those that
    /// are not mounted. If nobody can be asked there are none.
    fn survey(&self, mounted: &mut [Volume]) -> Vec<DormantVolume>;

    /// Mounts a volume and tells where its files are.
    ///
    /// # Errors
    ///
    /// Fails when it is gone, or the system refuses.
    fn mount(&self, device: &Device) -> Result<AbsPath, DriveError>;

    /// Unlocks an encrypted volume, mounts what is in it, and tells where that is.
    ///
    /// # Errors
    ///
    /// Fails with a wrong passphrase, and as [`mount`](Self::mount) does.
    fn unlock(&self, device: &Device, passphrase: &Passphrase) -> Result<AbsPath, DriveError>;

    /// Takes a volume or a whole device away. Everything is written before it returns.
    ///
    /// # Errors
    ///
    /// Fails while it is in use, and when the system refuses.
    fn release(&self, release: &Release) -> Result<(), DriveError>;
}

/// The service where there is none.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoDrives;

impl DriveService for NoDrives {
    fn survey(&self, _: &mut [Volume]) -> Vec<DormantVolume> {
        Vec::new()
    }

    fn mount(&self, _: &Device) -> Result<AbsPath, DriveError> {
        Err(DriveError::NotOffered)
    }

    fn unlock(&self, _: &Device, _: &Passphrase) -> Result<AbsPath, DriveError> {
        Err(DriveError::NotOffered)
    }

    fn release(&self, _: &Release) -> Result<(), DriveError> {
        Err(DriveError::NotOffered)
    }
}

/// The service of this system.
#[must_use]
pub fn service() -> Arc<dyn DriveService> {
    #[cfg(target_os = "linux")]
    return Arc::new(udisks::UDisks);
    #[cfg(not(target_os = "linux"))]
    return Arc::new(NoDrives);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_passphrase_is_never_shown() {
        assert!(Passphrase::parse(String::new()).is_none());
        let passphrase = Passphrase::parse("open sesame".into()).unwrap();
        assert!(!format!("{passphrase:?}").contains("sesame"));
    }

    /// Only looks, and mounts nothing.
    #[test]
    #[ignore = "depends on the computer it runs on"]
    fn show_what_is_there() {
        let mut mounted = crate::volumes::volumes();
        let dormant = service().survey(&mut mounted);
        for volume in mounted {
            println!("{}: {:?}", volume.name, volume.release);
        }
        for volume in dormant {
            println!("{volume:?}");
        }
    }
}
