//! [`Target`]: something that can be analysed, and what is known of it before.

use gpui_kit::SharedString;
use gpui_kit::assets::IconName;
use onyx_core::{AbsPath, Capacity, VolumeKind};
use onyx_ui::tokens::Vein;

use super::UsageView;

/// A line of the overview.
#[derive(Clone, Debug)]
pub(super) struct Target {
    pub(super) folder: AbsPath,
    pub(super) name: SharedString,
    pub(super) nature: Nature,
    /// Of the drive, or the one that the folder is on.
    pub(super) capacity: Option<Capacity>,
    pub(super) vein: Vein,
}

/// What a target is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Nature {
    Home,
    Folder,
    Drive(VolumeKind),
}

impl Target {
    /// Any other folder.
    pub(super) fn folder(folder: &AbsPath) -> Self {
        let name = folder.name().map(|name| name.display().to_string());
        let name = name.unwrap_or_else(|| folder.as_path().display().to_string());
        Self {
            folder: folder.clone(),
            name: name.into(),
            nature: Nature::Folder,
            capacity: None,
            vein: Vein::Azure,
        }
    }

    pub(super) fn title(&self) -> SharedString {
        format!("Usage of {}", self.name).into()
    }

    pub(super) const fn icon(&self) -> IconName {
        match self.nature {
            Nature::Home => IconName::House,
            Nature::Folder => IconName::Folder,
            Nature::Drive(VolumeKind::System | VolumeKind::Internal) => IconName::HardDrive,
            Nature::Drive(VolumeKind::Removable) => IconName::Usb,
            Nature::Drive(VolumeKind::Network) => IconName::Network,
        }
    }
}

impl UsageView {
    /// The home folder, and then the drives.
    pub(super) fn targets(&self) -> Vec<Target> {
        let home = self.home.as_ref().map(|home| {
            let around = self.drives.iter().filter(|(drive, _)| {
                let folder = &drive.folder;
                folder == home || home.is_below(folder)
            });
            let on = around.max_by_key(|(drive, _)| drive.folder.as_path().components().count());
            Target {
                folder: home.clone(),
                name: "Home".into(),
                nature: Nature::Home,
                capacity: on.and_then(|(drive, _)| drive.capacity),
                vein: on.map_or(Vein::Azure, |(_, vein)| *vein),
            }
        });
        let drives = self.drives.iter().map(|(drive, vein)| Target {
            folder: drive.folder.clone(),
            name: drive.name.clone().into(),
            nature: Nature::Drive(drive.kind),
            capacity: drive.capacity,
            vein: *vein,
        });
        home.into_iter().chain(drives).collect()
    }
}
