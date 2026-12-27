//! Single pictures: small ones for places in a film, and the cover of a song.

use std::path::Path;
use std::time::Duration;

use onyx_core::{AbsPath, Category};
use onyx_fs::category_by_name;

use crate::decoder::{Decoder, Opened, PlayError, Request};
use crate::dimmer::Dimmer;
use crate::film::{Film, Size};
use crate::stream::fill;

/// Bytes of a picture with four for each pixel, blue first.
pub struct Still {
    /// How large it is.
    pub size: Size,
    /// All rows, one after the other.
    pub pixels: Vec<u8>,
}

/// Which small pictures a film has, so that each has to be made only once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stills {
    step: Duration,
}

impl Stills {
    /// More of them could not be told apart on the bar.
    const MOST: u32 = 200;
    /// Whole pictures are rarely closer together.
    const LEAST: Duration = Duration::from_secs(2);

    /// For a film that is so long.
    #[must_use]
    pub fn of(duration: Duration) -> Self {
        Self {
            step: (duration / Self::MOST).max(Self::LEAST),
        }
    }

    /// The number of the picture for a place.
    #[must_use]
    pub fn number(self, place: Duration) -> u32 {
        let number = place.as_millis() / self.step.as_millis().max(1);
        u32::try_from(number).unwrap_or(u32::MAX)
    }

    /// The place that the picture is taken from.
    #[must_use]
    pub fn place(self, number: u32) -> Duration {
        self.step.saturating_mul(number)
    }
}

/// Takes a picture near a place of a film. Blocks for a part of a second.
///
/// # Errors
///
/// Fails when the file is gone or damaged.
pub fn still_at(
    decoder: &dyn Decoder,
    (path, film): (&AbsPath, &Film),
    place: Duration,
    room: (f32, f32),
) -> Result<Still, PlayError> {
    let vision = film.vision.as_ref().ok_or(PlayError::Nothing)?;
    let (at, size) = (place.as_secs_f64(), vision.size.within(room));
    let mut still = read(decoder.open(path, film, Request::Still { at, size })?, size)?;
    if let Some(dimmer) = Dimmer::of(vision.colours) {
        dimmer.dim(&mut still.pixels);
    }
    Ok(still)
}

/// Reads the cover of a song: that in its file, or else a picture beside it. Blocks.
#[must_use]
pub fn cover_of(
    decoder: &dyn Decoder,
    path: &AbsPath,
    film: &Film,
    room: (f32, f32),
) -> Option<Still> {
    if let Some(cover) = film.cover {
        let size = cover.size.within(room);
        let opened = decoder.open(path, film, Request::Cover { size });
        let read = opened.and_then(|opened| read(opened, size));
        match read {
            Ok(still) => return Some(still),
            Err(error) => log::info!("the cover cannot be read: {error}"),
        }
    }
    let beside = beside(path)?;
    let picture = decoder.film(&beside).ok()?;
    still_at(decoder, (&beside, &picture), Duration::ZERO, room).ok()
}

fn read(mut opened: Opened, size: Size) -> Result<Still, PlayError> {
    let mut pixels = vec![0; size.bytes()];
    let is_whole = fill(&mut *opened.output, &mut pixels);
    is_whole
        .then_some(Still { size, pixels })
        .ok_or(PlayError::Damaged)
}

/// Names that a picture of an album has, the best one first.
const NAMES: [&str; 5] = ["cover", "folder", "front", "album", "albumart"];

/// The picture of the album that a song lies in.
fn beside(path: &AbsPath) -> Option<AbsPath> {
    let folder = path.parent()?;
    let list = std::fs::read_dir(folder.as_path()).ok()?;
    let rank = |name: &Path| {
        let stem = name.file_stem()?.to_str()?.to_ascii_lowercase();
        NAMES.iter().position(|wanted| *wanted == stem)
    };
    let found = list.filter_map(|entry| {
        let path = AbsPath::parse(entry.ok()?.path()).ok()?;
        let is_picture = category_by_name(&path.name()?) == Category::Image;
        let rank = rank(path.as_path()).filter(|_| is_picture)?;
        Some((rank, path))
    });
    found.min_by_key(|(rank, _)| *rank).map(|(_, path)| path)
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn places_close_together_share_a_picture() {
        let stills = Stills::of(Duration::from_secs(4000));
        let number = |seconds| stills.number(Duration::from_secs(seconds));
        assert_eq!(
            (number(0), number(19), number(20), number(4000)),
            (0, 0, 1, 200)
        );
        assert_eq!(stills.place(3), Duration::from_secs(60));
        let short = Stills::of(Duration::from_secs(3));
        assert_eq!(short.number(Duration::from_secs(3)), 1);
    }

    #[test]
    fn a_song_finds_the_picture_of_its_album() {
        let tree = Tree::new(&["song.mp3", "Folder.JPG", "cover.txt", "other.png"]);
        let song = AbsPath::parse(tree.at("song.mp3")).unwrap();
        let name = |path: Option<AbsPath>| path.map(|it| it.as_path().to_path_buf());
        assert_eq!(name(beside(&song)), Some(tree.at("Folder.JPG")));
        tree.write("cover.png", "");
        assert_eq!(name(beside(&song)), Some(tree.at("cover.png")));
    }
}
