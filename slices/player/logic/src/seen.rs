//! [`Seen`]: how far films were seen, so that they go on there, also after the next start
//! (PLY-08).

use std::time::Duration;

use onyx_core::{AbsPath, SeenPart};
use onyx_fs::{Stored, path_from_text, path_to_text};
use serde_json::{Value, json};

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;

/// So many are remembered. Then the one that was not seen for the longest time goes.
const MOST: usize = 500;

/// Who has only looked at the beginning wants to see it again.
const BEGINNING: Duration = Duration::from_secs(3);

/// The names at the end are not worth going on: the last part of the film, but at most this.
const END: Duration = Duration::from_secs(30);
const PART: u32 = 20;

/// Another film may have the same name one day. Then it has another length.
const SAME: Duration = Duration::from_secs(1);

/// The films that were not seen to their end, the last one at the end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen(Vec<Left>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Left {
    path: AbsPath,
    at: Duration,
    /// How long the film is, if it says so.
    whole: Option<Duration>,
}

impl Seen {
    /// Where a film of this length goes on. New ones begin at the beginning.
    #[must_use]
    pub fn at(&self, path: &AbsPath, whole: Option<Duration>) -> Duration {
        let left = self.0.iter().find(|left| left.path == *path);
        let is_same = |left: &&Left| match (left.whole, whole) {
            (Some(before), Some(now)) => before.abs_diff(now) < SAME,
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        left.filter(is_same).map_or(Duration::ZERO, |left| left.at)
    }

    /// How much was seen of each, where it is known how long it is.
    pub fn parts(&self) -> impl Iterator<Item = (&AbsPath, SeenPart)> {
        let part = |left: &Left| SeenPart::new(left.at, left.whole?);
        let films = self.0.iter();
        films.filter_map(move |left| Some((&left.path, part(left)?)))
    }

    /// Notes where a film was left. One that was hardly begun, or seen to its end, is
    /// forgotten.
    pub fn note(&mut self, path: &AbsPath, at: Duration, whole: Option<Duration>) {
        self.0.retain(|left| left.path != *path);
        let end = whole.map(|whole| whole.saturating_sub(END.min(whole / PART)));
        if at < BEGINNING || end.is_some_and(|end| at >= end) {
            return;
        }
        self.0.push(Left {
            path: path.clone(),
            at,
            whole,
        });
        self.trim();
    }

    /// Goes along with files and folders that were moved or renamed.
    pub fn follow(&mut self, moves: &[(AbsPath, AbsPath)]) {
        for (from, to) in moves {
            for left in &mut self.0 {
                if let Some(path) = left.path.moved_along(from, to) {
                    left.path = path;
                }
            }
        }
    }

    fn trim(&mut self) {
        let surplus = self.0.len().saturating_sub(MOST);
        self.0.drain(..surplus);
    }
}

impl Left {
    fn parse(json: &Value) -> Option<Self> {
        let time = |json: &Value| Duration::try_from_secs_f64(json.as_f64()?).ok();
        let whole = &json["of"];
        let whole = if whole.is_null() {
            None
        } else {
            Some(time(whole)?)
        };
        Some(Self {
            path: path_from_text(json["file"].as_str()?)?,
            at: time(&json["at"])?,
            whole,
        })
    }

    fn to_json(&self) -> Value {
        json!({
            "file": path_to_text(&self.path),
            "at": self.at.as_secs_f64(),
            "of": self.whole.map(|whole| whole.as_secs_f64()),
        })
    }
}

impl Stored for Seen {
    const FILE_NAME: &'static str = "films.json";
    const TITLE: &'static str = "The places where films were left";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let listed = json["films"].as_array();
        let films: Vec<_> = listed.into_iter().flatten().map(Left::parse).collect();
        let understood =
            json["version"] == VERSION && listed.is_some() && films.iter().all(Option::is_some);
        let mut seen = Self(films.into_iter().flatten().collect());
        seen.trim();
        (seen, understood)
    }

    fn to_text(&self) -> String {
        let films: Vec<_> = self.0.iter().map(Left::to_json).collect();
        format!("{:#}\n", json!({ "version": VERSION, "films": films }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(name: &str) -> AbsPath {
        AbsPath::parse(std::env::temp_dir().join(name)).unwrap()
    }

    const fn seconds(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn a_film_goes_on_where_it_was_left() {
        let (mut seen, film, whole) = (Seen::default(), path("a.mkv"), Some(seconds(3600)));
        assert_eq!(seen.at(&film, whole), Duration::ZERO);
        seen.note(&film, seconds(100), whole);
        seen.note(&film, seconds(200), whole);
        seen.note(&path("b.ts"), seconds(7), None);
        assert_eq!(seen.at(&film, whole), seconds(200));
        let parts: Vec<_> = seen
            .parts()
            .map(|(path, it)| (path, it.hundredths()))
            .collect();
        assert_eq!(parts, [(&film, 5)]);
        // Another one with the same name.
        assert_eq!(seen.at(&film, Some(seconds(300))), Duration::ZERO);
        assert_eq!(seen.at(&film, None), Duration::ZERO);
        assert_eq!(Seen::parse(&seen.to_text()), (seen, true));
    }

    #[test]
    fn the_beginning_and_the_end_are_not_worth_it() {
        let (mut seen, film) = (Seen::default(), path("a.mkv"));
        for (at, whole) in [(2, 3600), (3580, 3600), (96, 100)] {
            seen.note(&film, seconds(50), Some(seconds(whole)));
            seen.note(&film, seconds(at), Some(seconds(whole)));
            assert_eq!(seen, Seen::default(), "{at} of {whole}");
        }
    }

    #[test]
    fn it_goes_along_with_its_folder() {
        let mut seen = Seen::default();
        seen.note(&path("old/a.mkv"), seconds(9), None);
        seen.follow(&[(path("old"), path("new"))]);
        assert_eq!(seen.at(&path("new/a.mkv"), None), seconds(9));
    }

    #[test]
    fn only_so_many_are_kept_and_nonsense_is_left_out() {
        let mut seen = Seen::default();
        for number in 0..=MOST {
            seen.note(&path(&number.to_string()), seconds(9), None);
        }
        assert_eq!(seen.0.len(), MOST);
        assert_eq!(seen.at(&path("0"), None), Duration::ZERO);

        let good = path_to_text(&path("a"));
        let films = json!([{ "file": good, "at": 5 }, { "file": good, "at": -5 }, 3]);
        let text = json!({ "version": 1, "films": films }).to_string();
        let (seen, understood) = Seen::parse(&text);
        assert_eq!(seen.at(&path("a"), None), seconds(5));
        assert_eq!((seen.0.len(), understood), (1, false));
    }
}
