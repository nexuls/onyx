//! [`Board`]: everything the sidebar lists, in its order.

use onyx_core::{AbsPath, StandardFolder, Volume};

use crate::{Pins, Places};

/// The content of the sidebar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Board {
    /// What the system offers.
    pub places: Places,
    /// What the user added.
    pub pins: Pins,
}

/// One line of the sidebar. The same folder may be there twice, for example as
/// a drive and because it was pinned, and these are different lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot<'a> {
    /// Home, Documents and so on.
    Standard(StandardFolder, &'a AbsPath),
    /// A folder the user pinned.
    Pinned(&'a AbsPath),
    /// A mounted volume.
    Drive(&'a Volume),
}

impl<'a> Spot<'a> {
    /// The folder to go to.
    #[must_use]
    pub const fn folder(self) -> &'a AbsPath {
        match self {
            Self::Standard(_, folder) | Self::Pinned(folder) => folder,
            Self::Drive(volume) => &volume.folder,
        }
    }
}

impl Board {
    /// Every line from the top to the bottom.
    pub fn spots(&self) -> impl Iterator<Item = Spot<'_>> {
        let folders = self.places.folders.iter();
        let folders = folders.map(|(kind, folder)| Spot::Standard(*kind, folder));
        let pins = self.pins.iter().map(Spot::Pinned);
        let drives = self.places.volumes.iter().map(Spot::Drive);
        folders.chain(pins).chain(drives)
    }

    /// The closest line that holds a folder, or is it, by its position. Inside
    /// Documents that is Documents, although Home and the drive hold it as well.
    /// Of two that are as close it is the upper one.
    #[must_use]
    pub fn around(&self, folder: &AbsPath) -> Option<usize> {
        let depth = |spot: Spot<'_>| {
            let place = spot.folder().as_path();
            let inside = folder.as_path().starts_with(place);
            inside.then(|| place.components().count())
        };
        let spots = self.spots().enumerate();
        let holding = spots.filter_map(|(at, spot)| Some((depth(spot)?, at)));
        let closest = holding.reduce(|best, next| if next.0 > best.0 { next } else { best });
        closest.map(|(_, at)| at)
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use onyx_core::VolumeKind;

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
            }],
        };
        let board = Board { places, pins };
        for (folder, position) in [
            ("/home/me/Music/live", 1),
            ("/home/me/Music/live/2026/may", 2),
            // Only whole names count.
            ("/home/me/Music2", 0),
            ("/etc", 4),
        ] {
            assert_eq!(board.around(&path(folder)), Some(position), "{folder}");
        }
    }
}
