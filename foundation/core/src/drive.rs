//! What can be done with a drive besides looking at its files: mounting it, unlocking
//! it, and taking it away.

use std::sync::Arc;

use crate::{ByteSize, VolumeKind};

/// What the system calls a volume, mounted or not. Only the service that gave it knows
/// what it means, so it is handed back unchanged.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Device(Arc<str>);

impl Device {
    /// For the service that lists volumes.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self(name.into())
    }

    /// The name that was given.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.0
    }
}

/// How a mounted volume can be taken away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Release {
    /// It cannot, because the system lives on it, or nobody knows how.
    Never,
    /// Its files go, and the drive stays.
    Unmount(Device),
    /// The whole device goes, with every volume on it, and can be unplugged.
    Eject(Device),
}

impl Release {
    /// What to hand to the service, if there is anything to do.
    #[must_use]
    pub const fn device(&self) -> Option<&Device> {
        match self {
            Self::Never => None,
            Self::Unmount(device) | Self::Eject(device) => Some(device),
        }
    }
}

/// Whether a volume shows its files to anybody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock {
    /// It only has to be mounted.
    Open,
    /// It is encrypted and needs a passphrase first.
    Locked,
}

/// A volume that is there, but not mounted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DormantVolume {
    /// What to call it.
    pub name: String,
    /// What to hand to the service.
    pub device: Device,
    /// How it is attached.
    pub kind: VolumeKind,
    /// How large it is.
    pub size: ByteSize,
    /// Whether it needs a passphrase.
    pub lock: Lock,
}
