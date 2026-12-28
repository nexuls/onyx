//! [`Shown`]: which places the user wants to see.

use onyx_core::{StandardFolder, VolumeKind};

use crate::Spot;

onyx_fs::stored! {
    /// The choices of the user about what the sidebar lists. Pinned folders are always there,
    /// since they are there by choice already.
    pub struct Shown in "places.json", "The settings of the places" {
        /// The folder of the user.
        home: bool = true, "home";
        /// What lies on the desktop.
        desktop: bool = true, "desktop";
        /// Documents.
        documents: bool = true, "documents";
        /// Downloads.
        downloads: bool = true, "downloads";
        /// Music.
        music: bool = true, "music";
        /// Pictures.
        pictures: bool = true, "pictures";
        /// Videos.
        videos: bool = true, "videos";
        /// What was thrown away.
        trash: bool = true, "trash";
        /// Drives that are in use.
        drives: bool = true, "drives";
        /// Drives that have to be mounted first.
        dormant: bool = true, "unmounted drives";
        /// Drives of other computers.
        network: bool = true, "network drives";
    }
}

impl Shown {
    /// Whether one of the standard folders is wanted.
    #[must_use]
    pub const fn folder(&self, folder: StandardFolder) -> bool {
        match folder {
            StandardFolder::Home => self.home,
            StandardFolder::Desktop => self.desktop,
            StandardFolder::Documents => self.documents,
            StandardFolder::Downloads => self.downloads,
            StandardFolder::Music => self.music,
            StandardFolder::Pictures => self.pictures,
            StandardFolder::Videos => self.videos,
        }
    }

    pub(crate) const fn allows(&self, spot: Spot<'_>) -> bool {
        match spot {
            Spot::Standard(folder, _) => self.folder(folder),
            Spot::Trash => self.trash,
            Spot::Pinned(_) => true,
            Spot::Drive(volume) => match volume.kind {
                VolumeKind::Network => self.network,
                VolumeKind::System | VolumeKind::Internal | VolumeKind::Removable => self.drives,
            },
            Spot::Dormant(_) => self.dormant,
        }
    }
}
