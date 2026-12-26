//! Places a user goes to often: standard folders and volumes.

use crate::{AbsPath, Capacity, Release};

/// A folder that systems create for every user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum StandardFolder {
    Home,
    Desktop,
    Documents,
    Downloads,
    Music,
    Pictures,
    Videos,
}

impl StandardFolder {
    /// Every folder, in the order shown.
    pub const ALL: [Self; 7] = [
        Self::Home,
        Self::Desktop,
        Self::Documents,
        Self::Downloads,
        Self::Music,
        Self::Pictures,
        Self::Videos,
    ];
}

/// How a volume is attached.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VolumeKind {
    /// Holds the system.
    System,
    /// Another drive or partition of this computer.
    Internal,
    /// Can be unplugged.
    Removable,
    /// On another computer, so any access may take long.
    Network,
}

/// A mounted file system with files of the user or the system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    /// What to call it.
    pub name: String,
    /// Where its files are.
    pub folder: AbsPath,
    /// How it is attached.
    pub kind: VolumeKind,
    /// How full it is, when that can be found out quickly.
    pub capacity: Option<Capacity>,
    /// Whether it can be taken away.
    pub release: Release,
}
