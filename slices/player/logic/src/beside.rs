//! [`Beside`]: the files before and after a film or a song in its folder (PLY-07).
//!
//! They are in the order of their names, as in a folder that nobody has sorted. A song is
//! followed by songs and a film by films, so that a video among the music does not come up
//! in the middle of an album.

use std::ops::ControlFlow;

use onyx_core::{AbsPath, Category, EntryName, NameKey};
use onyx_fs::{read_entry, read_folder};

use crate::decoder::{is_called_music, plays};

/// The next file, or the one before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Towards the end of the folder.
    On,
    /// Towards its beginning.
    Back,
}

/// What can be played before and after a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Beside {
    before: Option<AbsPath>,
    after: Option<AbsPath>,
}

impl Beside {
    /// Looks at the folder around a file, which may be gone itself. Blocks.
    #[must_use]
    pub fn read(file: &AbsPath) -> Self {
        Self::among(file, plays)
    }

    fn among(file: &AbsPath, plays: impl Fn(&AbsPath) -> bool) -> Self {
        let (Some(folder), Some(name)) = (file.parent(), file.name()) else {
            return Self::default();
        };
        // Whoever plays a hidden one wants to hear those as well.
        let with_hidden = read_entry(&folder, &name).is_some_and(|entry| entry.hidden);
        let mut files = Vec::new();
        let read = read_folder(&folder, |entry| {
            let may_play = match entry.category {
                // Recordings of the television are called like programs.
                Category::Audio | Category::Video | Category::Code => true,
                Category::Folder
                | Category::Image
                | Category::Document
                | Category::Archive
                | Category::Other => false,
            };
            if may_play && !entry.kind.opens_as_folder() && (with_hidden || !entry.hidden) {
                files.push(keyed(entry.name));
            }
            ControlFlow::Continue(())
        });
        if let Err(error) = read {
            log::info!("nothing is beside this file: {error}");
        }
        files.sort_unstable();
        let own = keyed(name);
        let (before, after) = (
            files.partition_point(|it| *it < own),
            files.partition_point(|it| *it <= own),
        );
        let is_music = is_called_music(file);
        let path = |(_, name): &(NameKey, EntryName)| {
            let path = folder.join(name);
            (is_called_music(&path) == is_music && plays(&path)).then_some(path)
        };
        Self {
            before: files[..before].iter().rev().find_map(path),
            after: files[after..].iter().find_map(path),
        }
    }

    /// The one on this side.
    #[must_use]
    pub const fn get(&self, way: Way) -> Option<&AbsPath> {
        match way {
            Way::On => self.after.as_ref(),
            Way::Back => self.before.as_ref(),
        }
    }
}

fn keyed(name: EntryName) -> (NameKey, EntryName) {
    let key = NameKey::new(&name.display().to_string().to_lowercase());
    (key, name)
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn songs_follow_songs_and_films_follow_films() {
        let tree = Tree::new(&[
            "1 one.mp3 = 1",
            "2 cover.jpg = 1",
            "2 two.ogg = 1",
            "3 film.mp4 = 1",
            "4 program.ts = 1",
            "10 ten.flac = 1",
            "11 last.mkv = 1",
            "20 folder.mp3/",
        ]);
        // Windows hides files by a mark, not by their name.
        if !cfg!(windows) {
            tree.write(".12 hidden.mp3", "1");
        }
        let path = |name: &str| AbsPath::parse(tree.at(name)).unwrap();
        let beside = |name: &str| {
            let found = Beside::among(&path(name), |it| it != &path("4 program.ts"));
            let name = |way| {
                found
                    .get(way)
                    .map(|it| it.name().unwrap().display().to_string())
            };
            (name(Way::Back), name(Way::On))
        };
        let some = |name: &str| Some(name.to_owned());
        assert_eq!(beside("1 one.mp3"), (None, some("2 two.ogg")));
        assert_eq!(
            beside("2 two.ogg"),
            (some("1 one.mp3"), some("10 ten.flac"))
        );
        assert_eq!(beside("10 ten.flac"), (some("2 two.ogg"), None));
        assert_eq!(beside("3 film.mp4"), (None, some("11 last.mkv")));
        // One that was deleted has neighbours all the same.
        assert_eq!(
            beside("5 gone.mp3"),
            (some("2 two.ogg"), some("10 ten.flac"))
        );
    }
}
