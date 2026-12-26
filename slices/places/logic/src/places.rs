//! [`Places`]: what the system offers.

use onyx_core::{AbsPath, DormantVolume, StandardFolder, Volume};

/// The places at one moment, each list in the order to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    /// Home, Documents and so on, as far as they exist.
    pub folders: Vec<(StandardFolder, AbsPath)>,
    /// The mounted volumes.
    pub volumes: Vec<Volume>,
    /// Those that are there, but not mounted.
    pub dormant: Vec<DormantVolume>,
}
