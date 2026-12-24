//! [`Places`]: what the sidebar lists.

use onyx_core::{AbsPath, StandardFolder, Volume};

/// The places at one moment, each list in the order to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    /// Home, Documents and so on, as far as they exist.
    pub folders: Vec<(StandardFolder, AbsPath)>,
    /// The mounted volumes.
    pub volumes: Vec<Volume>,
}

impl Places {
    /// Every place from the top to the bottom.
    pub fn iter(&self) -> impl Iterator<Item = &AbsPath> {
        let folders = self.folders.iter().map(|(_, folder)| folder);
        folders.chain(self.volumes.iter().map(|volume| &volume.folder))
    }

    /// The closest place that holds a folder, or is it. Inside Documents that
    /// is Documents, although Home and the drive hold it as well.
    #[must_use]
    pub fn around(&self, folder: &AbsPath) -> Option<&AbsPath> {
        self.iter()
            .filter(|place| folder.as_path().starts_with(place.as_path()))
            .max_by_key(|place| place.as_path().components().count())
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
        for (folder, place) in [
            ("/home/me/Music/live", "/home/me/Music"),
            // Only whole names count.
            ("/home/me/Music2", "/home/me"),
            ("/etc", "/"),
        ] {
            assert_eq!(places.around(&path(folder)), Some(&path(place)));
        }
    }
}
