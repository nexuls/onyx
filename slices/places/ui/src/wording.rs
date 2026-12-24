//! The name and icon of each kind of place.

use gpui_kit::assets::IconName;
use onyx_core::{StandardFolder, VolumeKind};

pub(crate) fn folder_name(folder: StandardFolder) -> &'static str {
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

pub(crate) fn folder_icon(folder: StandardFolder) -> IconName {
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

pub(crate) fn volume_icon(kind: VolumeKind) -> IconName {
    match kind {
        VolumeKind::System | VolumeKind::Internal => IconName::HardDrive,
        VolumeKind::Removable => IconName::Usb,
        VolumeKind::Network => IconName::Network,
    }
}
