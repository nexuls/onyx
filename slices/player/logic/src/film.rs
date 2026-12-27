//! [`Film`]: what is in a file that can be played, be it a film or a song.

use std::time::Duration;

/// Width and height in pixels. Neither is ever zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    width: u32,
    height: u32,
}

impl Size {
    /// More than any screen has. A file may claim anything.
    const MOST: u32 = 16_384;

    /// `None` if there is nothing to see, or more than can be.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Option<Self> {
        let is_fine = |side| (1..=Self::MOST).contains(&side);
        (is_fine(width) && is_fine(height)).then_some(Self { width, height })
    }

    /// From left to right.
    #[must_use]
    pub const fn width(self) -> u32 {
        self.width
    }

    /// From top to bottom.
    #[must_use]
    pub const fn height(self) -> u32 {
        self.height
    }

    /// Bytes of a picture with four for each pixel.
    #[must_use]
    pub const fn bytes(self) -> usize {
        self.width as usize * self.height as usize * 4
    }

    /// The largest size with the same shape that fits into this room, but never larger than
    /// this. Both sides are even, as most formats want it.
    #[must_use]
    pub fn within(self, room: (f32, f32)) -> Self {
        #[expect(clippy::cast_precision_loss, reason = "both have at most 14 bits")]
        let (width, height) = (self.width as f32, self.height as f32);
        let part = (room.0 / width).min(room.1 / height).min(1.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it lies between two and the width"
        )]
        let even = |side: f32| ((side * part / 2.0).round() as u32 * 2).max(2);
        Self {
            width: even(width),
            height: even(height),
        }
    }
}

/// Pictures in a second, as a fraction: films of the television have 30000/1001.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    pub(crate) pictures: u32,
    pub(crate) seconds: u32,
}

impl Rate {
    /// More would only be dropped by nearly every screen.
    pub(crate) const MOST: Self = Self {
        pictures: 60,
        seconds: 1,
    };

    /// Pictures in a second.
    #[must_use]
    pub fn per_second(self) -> f64 {
        f64::from(self.pictures) / f64::from(self.seconds)
    }

    /// How long each picture stays.
    #[must_use]
    pub fn time(self) -> f64 {
        f64::from(self.seconds) / f64::from(self.pictures)
    }
}

/// How far a film has to be turned to the right. Phones film so and only note it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turned {
    /// Not at all, or upside down, which has the same shape.
    #[default]
    Lying,
    /// By a quarter, so width and height change places.
    Upright,
}

/// What the numbers in a film mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Colours {
    /// What the file says, or what is usual.
    AsTold,
    /// Those of high definition. The file does not say so, but its size does.
    High,
    /// Much brighter than ordinary screens (HDR), in the way of films.
    Pq,
    /// The same in the way of the television.
    Hlg,
}

/// The pictures of a film.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vision {
    /// Its number in the file.
    pub(crate) index: u32,
    /// As it has to be shown: turned, and with square pixels.
    pub size: Size,
    /// How many pictures are shown in a second.
    pub rate: Rate,
    /// The short name of the format, such as `h264`.
    pub codec: String,
    /// What its numbers mean.
    pub(crate) colours: Colours,
}

/// One of the sounds of a film.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundTrack {
    /// Its number in the file.
    pub(crate) index: u32,
    /// The short name of the format, such as `aac`.
    pub codec: String,
    /// As the file writes it, mostly three letters.
    pub language: Option<String>,
    /// What the file calls it.
    pub title: Option<String>,
}

/// The picture of a song that lies in its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cover {
    /// Its number in the file.
    pub(crate) index: u32,
    /// As it is stored.
    pub size: Size,
}

/// How subtitles are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Script {
    /// Words, which can be drawn in any size.
    Words,
    /// Pictures of words, as on discs. They have to be laid over the film.
    Pictures,
}

/// Some of the subtitles of a film.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleTrack {
    /// Its number in the file.
    pub(crate) index: u32,
    /// How they are stored.
    pub script: Script,
    /// As the file writes it, mostly three letters.
    pub language: Option<String>,
    /// What the file calls it.
    pub title: Option<String>,
}

/// A part of a film with a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chapter {
    /// Where it begins.
    pub start: Duration,
    /// What the file calls it.
    pub title: Option<String>,
}

/// What can be played of a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Film {
    /// `None` when the file does not say it.
    pub duration: Option<Duration>,
    /// `None` for music, also if it has a cover.
    pub vision: Option<Vision>,
    /// The first one is played unless the user wants another one.
    pub sounds: Vec<SoundTrack>,
    /// In the order of the file.
    pub subtitles: Vec<SubtitleTrack>,
    /// The picture of a song.
    pub cover: Option<Cover>,
    /// In their order. Empty for most files.
    pub chapters: Vec<Chapter>,
    /// It has no list of its pictures, so a jump may land after its place.
    pub(crate) jumps_loosely: bool,
    /// The length is written in it, and not guessed from a part of it.
    pub(crate) knows_length: bool,
    /// The title that is written in the file.
    pub title: Option<String>,
    /// Who made it, mostly in songs.
    pub artist: Option<String>,
    /// The album that a song is from.
    pub album: Option<String>,
}

impl Vision {
    /// Whether it was made for brighter screens (HDR).
    #[must_use]
    pub const fn is_bright(&self) -> bool {
        matches!(self.colours, Colours::Pq | Colours::Hlg)
    }
}

impl Film {
    /// The chapter at this place.
    #[must_use]
    pub fn chapter_at(&self, place: Duration) -> Option<&Chapter> {
        self.chapters
            .iter()
            .rev()
            .find(|chapter| chapter.start <= place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_keeps_its_shape_and_never_grows() {
        let film = Size::new(1920, 1080).unwrap();
        let within = |width, height| {
            let size = film.within((width, height));
            (size.width(), size.height())
        };
        assert_eq!(within(960.0, 2000.0), (960, 540));
        assert_eq!(within(4000.0, 3000.0), (1920, 1080));
        assert_eq!(within(0.0, 0.0), (2, 2));
        assert_eq!(Size::new(0, 5), None);
        assert_eq!(Size::new(5, 70_000), None);
    }
}
