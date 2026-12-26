//! The name and icon of each kind of place.

use gpui_kit::assets::IconName;
use gpui_kit::{ElementId, SharedString};
use onyx_core::{Lock, StandardFolder, VolumeKind};
use onyx_places::Spot;

/// What a line of the sidebar looks like.
pub(crate) fn face(spot: Spot<'_>) -> (IconName, SharedString) {
    match spot {
        Spot::Standard(kind, _) => (folder_icon(kind), folder_name(kind).into()),
        Spot::Trash => (IconName::Trash, "Trash".into()),
        Spot::Pinned(folder) => {
            let name = folder.name().map(|name| name.display().to_string());
            let name = name.unwrap_or_else(|| folder.as_path().display().to_string());
            (IconName::Folder, name.into())
        }
        Spot::Drive(volume) => (volume_icon(volume.kind), (&volume.name).into()),
        Spot::Dormant(volume) => {
            let icon = match volume.lock {
                Lock::Open => volume_icon(volume.kind),
                Lock::Locked => IconName::Lock,
            };
            (icon, (&volume.name).into())
        }
    }
}

/// Follows the place and not its position. A folder may be there twice.
pub(crate) fn line_id(spot: Spot<'_>) -> ElementId {
    let section = match spot {
        Spot::Dormant(volume) => {
            let device = volume.device.name();
            return ElementId::from(SharedString::from(format!("dormant {device}")));
        }
        Spot::Standard(..) => "folder",
        Spot::Trash => "trash",
        Spot::Pinned(_) => "pin",
        Spot::Drive(_) => "drive",
    };
    let path = spot.folder().map(|folder| folder.as_path().display());
    let path = path.map_or_default(|path| path.to_string());
    ElementId::from(SharedString::from(format!("{section} {path}")))
}

fn folder_name(folder: StandardFolder) -> &'static str {
    match folder {
        StandardFolder::Home => "Home",
        StandardFolder::Desktop => "Desktop",
        StandardFolder::Documents => "Documents",
        StandardFolder::Downloads => "Downloads",
        StandardFolder::Music => "Music",
        StandardFolder::Pictures => "Pictures",
        StandardFolder::Videos => "Videos",
    }
}

fn folder_icon(folder: StandardFolder) -> IconName {
    match folder {
        StandardFolder::Home => IconName::House,
        StandardFolder::Desktop => IconName::Monitor,
        StandardFolder::Documents => IconName::FileText,
        StandardFolder::Downloads => IconName::Download,
        StandardFolder::Music => IconName::Music,
        StandardFolder::Pictures => IconName::Image,
        StandardFolder::Videos => IconName::Film,
    }
}

fn volume_icon(kind: VolumeKind) -> IconName {
    match kind {
        VolumeKind::System | VolumeKind::Internal => IconName::HardDrive,
        VolumeKind::Removable => IconName::Usb,
        VolumeKind::Network => IconName::Network,
    }
}
