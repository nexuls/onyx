//! [`Board`]: everything the sidebar lists, in its order.

use onyx_core::{AbsPath, DormantVolume, StandardFolder, Volume};

use crate::{Pins, Places, Shown};

/// The content of the sidebar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Board {
    /// What the system offers.
    pub places: Places,
    /// What the user added.
    pub pins: Pins,
    /// Whether there is a trash to look into.
    pub trash: bool,
    /// What the user wants to see of all that.
    pub shown: Shown,
}

/// One line of the sidebar. The same folder may be there twice, for example as
/// a drive and because it was pinned, and these are different lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot<'a> {
    /// Home, Documents and so on.
    Standard(StandardFolder, &'a AbsPath),
    /// What was thrown away.
    Trash,
    /// A folder the user pinned.
    Pinned(&'a AbsPath),
    /// A mounted volume.
    Drive(&'a Volume),
    /// A volume that has to be mounted first.
    Dormant(&'a DormantVolume),
}

impl<'a> Spot<'a> {
    /// The folder to go to. The trash is no folder, and a drive that is not mounted has
    /// none yet.
    #[must_use]
    pub const fn folder(self) -> Option<&'a AbsPath> {
        match self {
            Self::Standard(_, folder) | Self::Pinned(folder) => Some(folder),
            Self::Drive(volume) => Some(&volume.folder),
            Self::Trash | Self::Dormant(_) => None,
        }
    }
}

impl Board {
    /// Every line that is shown, from the top to the bottom.
    pub fn spots(&self) -> impl Iterator<Item = Spot<'_>> {
        let folders = self.places.folders.iter();
        let folders = folders.map(|(kind, folder)| Spot::Standard(*kind, folder));
        let trash = self.trash.then_some(Spot::Trash);
        let pins = self.pins.iter().map(Spot::Pinned);
        let drives = self.places.volumes.iter().map(Spot::Drive);
        let dormant = self.places.dormant.iter().map(Spot::Dormant);
        let system = folders.chain(trash);
        let all = system.chain(pins).chain(drives).chain(dormant);
        all.filter(|spot| self.shown.allows(*spot))
    }

    /// The closest line that holds a folder, or is it, by its position. Inside
    /// Documents that is Documents, although Home and the drive hold it as well.
    /// Of two that are as close it is the upper one.
    #[must_use]
    pub fn around(&self, folder: &AbsPath) -> Option<usize> {
        let depth = |spot: Spot<'_>| {
            let place = spot.folder()?.as_path();
            let inside = folder.as_path().starts_with(place);
            inside.then(|| place.components().count())
        };
        let spots = self.spots().enumerate();
        let holding = spots.filter_map(|(at, spot)| Some((depth(spot)?, at)));
        let closest = holding.reduce(|best, next| if next.0 > best.0 { next } else { best });
        closest.map(|(_, at)| at)
    }

    /// The volume that holds the folder, and its position among all of them. It counts also
    /// when the drives are not shown.
    #[must_use]
    pub fn volume_of(&self, folder: &AbsPath) -> Option<(usize, &Volume)> {
        let volumes = self.places.volumes.iter().enumerate();
        let holding =
            volumes.filter(|(_, volume)| folder.as_path().starts_with(volume.folder.as_path()));
        holding.max_by_key(|(_, volume)| volume.folder.as_path().components().count())
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use onyx_core::{Release, VolumeKind};

    use super::*;

    #[test]
    fn a_folder_belongs_to_the_closest_place() {
        let path = |text| AbsPath::parse(text).unwrap();
        let mut pins = Pins::default();
        for pinned in ["/home/me/Music/live/2026", "/home/me/Music"] {
            pins.toggle(&path(pinned));
        }
        let places = Places {
            folders: vec![
                (StandardFolder::Home, path("/home/me")),
                (StandardFolder::Music, path("/home/me/Music")),
            ],
            volumes: vec![Volume {
                name: "System".into(),
                folder: path("/"),
                kind: VolumeKind::System,
                capacity: None,
                release: Release::Never,
            }],
            dormant: Vec::new(),
        };
        let mut board = Board {
            places,
            pins,
            trash: true,
            shown: Shown::default(),
        };
        for (folder, position) in [
            ("/home/me/Music/live", 1),
            ("/home/me/Music/live/2026/may", 3),
            // Only whole names count.
            ("/home/me/Music2", 0),
            ("/etc", 5),
        ] {
            assert_eq!(board.around(&path(folder)), Some(position), "{folder}");
        }
        assert_eq!(board.spots().nth(2), Some(Spot::Trash));
        let mut stick = board.places.volumes[0].clone();
        stick.folder = path("/run/stick");
        board.places.volumes.push(stick);
        let volume_of = |folder| board.volume_of(&path(folder)).map(|(at, _)| at);
        assert_eq!(volume_of("/run/stick/a"), Some(1));
        assert_eq!(volume_of("/run/sticker"), Some(0));
        // What is hidden holds nothing.
        board.shown.music = false;
        board.shown.trash = false;
        assert_eq!(board.around(&path("/home/me/Music/x")), Some(2));
        board.shown.drives = false;
        assert_eq!(board.around(&path("/etc")), None);
    }
}
