//! [`Habits`]: how the user likes to watch and listen, and its JSON form. It holds for all
//! films, also after the next start.

use onyx_core::Within;
use onyx_fs::{Field, Json};
use serde_json::json;

use crate::{Loudness, Speed, Volume, now_playing};

/// What happens at the end of a film.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AtEnd {
    /// Nothing.
    #[default]
    Stop,
    /// The same again.
    Repeat,
    /// The next file of the folder.
    Next,
}

onyx_fs::words!(AtEnd {
    AtEnd::Stop => "stop",
    AtEnd::Repeat => "repeat",
    AtEnd::Next => "next",
});

impl From<AtEnd> for now_playing::AtEnd {
    fn from(at_end: AtEnd) -> Self {
        match at_end {
            AtEnd::Stop => Self::Stop,
            AtEnd::Repeat => Self::Repeat,
            AtEnd::Next => Self::Next,
        }
    }
}

impl From<now_playing::AtEnd> for AtEnd {
    fn from(at_end: now_playing::AtEnd) -> Self {
        match at_end {
            now_playing::AtEnd::Stop => Self::Stop,
            now_playing::AtEnd::Repeat => Self::Repeat,
            now_playing::AtEnd::Next => Self::Next,
        }
    }
}

onyx_fs::words!(Loudness {
    Loudness::AsMade => "as made",
    Loudness::Even => "even",
});

impl Field for Volume {
    fn read(json: &Json) -> Option<Self> {
        let hundredths = u8::try_from(json["hundredths"].as_u64()?).ok()?;
        Self::new(hundredths, json["muted"].as_bool()?)
    }

    fn write(&self) -> Json {
        json!({
            "hundredths": self.hundredths(),
            "muted": self.is_silent() && self.hundredths() > 0,
        })
    }
}

/// As a factor, such as 1.25.
impl Field for Speed {
    fn read(json: &Json) -> Option<Self> {
        json.as_f64().map(Self::near)
    }

    fn write(&self) -> Json {
        self.factor().into()
    }
}

onyx_fs::stored! {
    /// The choices of the user about films and music.
    pub struct Habits in "player.json", "The settings of the player" {
        /// How loud it is.
        volume: Volume = Volume::default(), "volume";
        /// Whether quiet and loud parts are brought closer together.
        loudness: Loudness = Loudness::AsMade, "loudness";
        /// How fast a film begins.
        speed: Speed = Speed::NORMAL, "speed";
        /// What happens at the end.
        at_end: AtEnd = AtEnd::Stop, "at end";
        /// Whether subtitles are shown.
        has_words: bool = false, "subtitles";
        /// The name of the language that was chosen last for them.
        language: Option<String> = None, "subtitle language";
        /// How large they are, in hundredths of the usual size.
        words_size: Within<50, 300> = Within::nearest(100), "subtitle size";
        /// How strong their letters are, in hundredths. Some of them has to be seen.
        letters: Within<25, 100> = Within::nearest(100), "subtitle letters";
        /// How strong the ground behind them is.
        ground: Within<0, 100> = Within::nearest(75), "subtitle ground";
        /// Whether a film goes on where it was left.
        goes_on: bool = true, "go on where left";
        /// Whether a film goes into the corner when its tab is left while it plays.
        shrinks: bool = false, "small when left";
        /// Whether the desktop is told what plays.
        tells_desktop: bool = true, "tell the desktop";
    }
}

impl Habits {
    /// The sizes that subtitles go through step by step.
    pub const SIZES: [u32; 7] = [50, 75, 100, 125, 150, 200, 300];

    /// Larger subtitles, if there are any.
    pub fn grow_words(&mut self) {
        let larger = Self::SIZES
            .into_iter()
            .find(|it| *it > self.words_size.get());
        self.words_size = Within::nearest(larger.unwrap_or(u32::MAX));
    }

    /// Smaller subtitles, if there are any.
    pub fn shrink_words(&mut self) {
        let mut sizes = Self::SIZES.into_iter().rev();
        let smaller = sizes.find(|it| *it < self.words_size.get());
        self.words_size = Within::nearest(smaller.unwrap_or(0));
    }

    /// The next strength of the letters. After the strongest comes the weakest.
    pub const fn turn_letters(&mut self) {
        let now = self.letters.get();
        self.letters = Within::nearest(if now >= 100 { 25 } else { now + 25 });
    }

    /// The same for the ground behind them, which can also be gone.
    pub const fn turn_ground(&mut self) {
        let now = self.ground.get();
        self.ground = Within::nearest(if now >= 100 { 0 } else { now + 25 });
    }
}

#[cfg(test)]
mod tests {
    use onyx_fs::Stored as _;

    use super::*;

    #[test]
    fn everything_comes_back() {
        let habits = Habits {
            volume: Volume::at(0.6).toggled(),
            speed: Speed::near(1.25),
            at_end: AtEnd::Next,
            language: Some("Deutsch".into()),
            ..Habits::default()
        };
        assert_eq!(Habits::parse(&habits.to_text()), (habits, true));
        let (habits, understood) =
            Habits::parse(r#"{"version": 1, "volume": {"hundredths": 101, "muted": false}}"#);
        assert_eq!((habits, understood), (Habits::default(), false));
    }

    #[test]
    fn steps_end_or_begin_again() {
        let mut habits = Habits::default();
        for _ in 0..9 {
            habits.grow_words();
        }
        assert_eq!(habits.words_size.get(), 300);
        habits.shrink_words();
        assert_eq!(habits.words_size.get(), 200);
        for _ in 0..9 {
            habits.shrink_words();
        }
        assert_eq!(habits.words_size.get(), 50);
        habits.turn_letters();
        habits.turn_ground();
        habits.turn_ground();
        assert_eq!((habits.letters.get(), habits.ground.get()), (25, 0));
    }
}
