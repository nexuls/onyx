//! Films that are made up, for tests. A file with these lines is one:
//!
//! ```text
//! seconds 20
//! cut 12
//! picture 64 36
//! sound
//! chapter 10 The harbour
//! subtitles eng
//! cover
//! ```
//!
//! It has 30 pictures in a second. The first two bytes of each tell its number. With `cut`
//! the file ends too early, until it is written anew with more. With `guessed` its length is
//! not certain.

use std::io::{self, Cursor, Read};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use onyx_core::AbsPath;
use onyx_fs::open_file;

use crate::decoder::{Decoder, Opened, PlayError, Request};
use crate::film::{
    Chapter, Colours, Cover, Film, Rate, Script, Size, SoundTrack, SubtitleTrack, Vision,
};
use crate::growing::Growing;

/// Pictures in a second.
pub const PICTURES: u32 = 30;

static IS_MADE_UP: AtomicBool = AtomicBool::new(false);

/// From now on this process plays only films that are made up.
pub fn make_up() {
    IS_MADE_UP.store(true, Ordering::Relaxed);
}

/// Whether nothing may be heard.
#[must_use]
pub fn is_made_up() -> bool {
    IS_MADE_UP.load(Ordering::Relaxed)
}

pub(crate) fn decoder() -> Option<Arc<dyn Decoder>> {
    is_made_up().then(|| Arc::new(MadeUp) as Arc<dyn Decoder>)
}

/// Reads such files.
#[derive(Debug)]
pub struct MadeUp;

impl Decoder for MadeUp {
    fn film(&self, path: &AbsPath) -> Result<Film, PlayError> {
        let mut text = String::new();
        open_file(path)?.read_to_string(&mut text)?;
        let film = film(&text);
        let has_something = film.vision.is_some() || !film.sounds.is_empty();
        has_something.then_some(film).ok_or(PlayError::Nothing)
    }

    fn open(&self, path: &AbsPath, _: &Film, request: Request) -> Result<Opened, PlayError> {
        let mut file = open_file(path)?;
        let growing = Growing::new(&file);
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        let cut = text.lines().find_map(|line| line.strip_prefix("cut "));
        let cut = cut.and_then(|cut| cut.parse().ok()).unwrap_or(f64::MAX);
        let end = self::film(&text).duration.unwrap_or_default();
        let end = end.as_secs_f64().min(cut);
        let output: Box<dyn Read + Send> = match request {
            Request::Pictures { from, size, .. } => {
                let number = |at: f64| whole(at * f64::from(PICTURES));
                Box::new(Pictures {
                    size,
                    numbers: number(from)..number(end),
                    now: Cursor::default(),
                })
            }
            Request::Still { at, size } => {
                let number = whole(at * f64::from(PICTURES));
                Box::new(Pictures {
                    size,
                    numbers: number..number + 1,
                    now: Cursor::default(),
                })
            }
            Request::Cover { size } => Box::new(Pictures {
                size,
                numbers: 0..1,
                now: Cursor::default(),
            }),
            Request::Words { .. } => Box::new(Cursor::new(WORDS)),
            Request::Sound { from, .. } => {
                Box::new(io::repeat(0).take(u64::from(whole((end - from).max(0.0) * 48_000.0)) * 8))
            }
        };
        let running = Box::new(());
        Ok(Opened {
            output,
            running,
            growing,
        })
    }

    /// The file has them as they are.
    fn open_words(&self, path: &AbsPath) -> Result<Opened, PlayError> {
        let (output, running) = (Box::new(open_file(path)?), Box::new(()));
        Ok(Opened {
            output,
            running,
            growing: Growing::default(),
        })
    }
}

/// The subtitles of every film that has some.
const WORDS: &str = "1\n00:00:01,000 --> 00:00:05,000\nWhere is <i>she</i>?\n\n\
                     2\n00:00:06,000 --> 00:00:09,000\n{\\an8}Up here\n\n";

/// Reads the lines. What it does not know is left out.
#[must_use]
pub fn film(text: &str) -> Film {
    let mut film = Film {
        knows_length: true,
        ..Film::default()
    };
    for line in text.lines() {
        let words: Vec<_> = line.split_whitespace().collect();
        let number = |at: usize| words.get(at).and_then(|word| word.parse::<u32>().ok());
        match words.first().copied() {
            Some("seconds") => {
                film.duration = number(1).map(|it| Duration::from_secs(it.into()));
            }
            Some("guessed") => film.knows_length = false,
            Some("picture") => {
                let size = number(1).zip(number(2));
                let size = size.and_then(|(width, height)| Size::new(width, height));
                film.vision = size.map(|size| Vision {
                    index: 0,
                    size,
                    rate: Rate {
                        pictures: PICTURES,
                        seconds: 1,
                    },
                    codec: "made-up".into(),
                    colours: Colours::AsTold,
                });
            }
            Some("sound") => film.sounds.push(SoundTrack {
                index: 1,
                codec: "made-up".into(),
                language: None,
                title: None,
            }),
            Some("subtitles") => film.subtitles.push(SubtitleTrack {
                index: 2,
                script: Script::Words,
                language: words.get(1).map(|&word| word.to_owned()),
                title: None,
            }),
            Some("cover") => {
                let size = Size::new(8, 8);
                film.cover = size.map(|size| Cover { index: 3, size });
            }
            Some("chapter") => film.chapters.push(Chapter {
                start: Duration::from_secs(number(1).unwrap_or_default().into()),
                title: Some(words[2..].join(" ")),
            }),
            Some("title") => film.title = Some(words[1..].join(" ")),
            Some(_) | None => {}
        }
    }
    film
}

struct Pictures {
    size: Size,
    numbers: std::ops::Range<u32>,
    now: Cursor<Vec<u8>>,
}

impl Read for Pictures {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.now.read(buffer)?;
        if count > 0 {
            return Ok(count);
        }
        let Some(number) = self.numbers.next() else {
            return Ok(0);
        };
        let mut bytes = vec![0x60; self.size.bytes()];
        for pixel in bytes.as_chunks_mut::<4>().0 {
            pixel[3] = 0xff;
        }
        let number = number.to_le_bytes();
        bytes[..2].copy_from_slice(&number[..2]);
        self.now = Cursor::new(bytes);
        self.now.read(buffer)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "films for tests are short"
)]
fn whole(count: f64) -> u32 {
    count.round() as u32
}
