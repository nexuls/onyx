//! [`Decoder`]: who reads files. For the app that is the installed `ffmpeg`, which gets the
//! arguments that are made here. Tests have films that are made up.

use std::fs::File;
use std::io::{self, Read, Seek as _};
use std::path::Path;
use std::sync::{Arc, OnceLock};

use onyx_core::{AbsPath, Category};
use onyx_fs::{ChangeError, category_by_name, open_file};
use onyx_platform::ffmpeg::Ffmpeg;

use crate::film::{Film, Rate, Size, Vision};
use crate::probe;
use crate::stretch::RATE;

/// Recordings of the television have a whole picture at least so often, in seconds.
const EARLY: f64 = 1.0;

/// Reads films and songs. All calls may block.
pub trait Decoder: Send + Sync {
    /// What is in a file.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be read, or has nothing to play.
    fn film(&self, path: &AbsPath) -> Result<Film, PlayError>;

    /// Begins to decode a part of it.
    ///
    /// # Errors
    ///
    /// Fails when the file is gone, or the program does not start.
    fn open(&self, path: &AbsPath, film: &Film, request: Request) -> Result<Opened, PlayError>;
}

/// What to decode, until the end of the film.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Request {
    /// Pictures with four bytes for each pixel, blue first, at an even rate.
    Pictures {
        /// The place of the first one, in seconds.
        from: f64,
        /// How large they shall be.
        size: Size,
    },
    /// Two samples of 32 bits for each moment, 48000 moments in a second.
    Sound {
        /// The place of the first one, in seconds.
        from: f64,
        /// Which one of [`Film::sounds`].
        track: usize,
    },
}

/// Something that is being decoded.
pub struct Opened {
    /// The bytes.
    pub output: Box<dyn Read + Send>,
    /// Dropping it ends the work.
    pub running: Box<dyn Send>,
}

/// Why a file is not played.
#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    /// There is no `ffmpeg`.
    #[error("ffmpeg is not installed")]
    NoProgram,
    /// The file is gone, or may not be read.
    #[error("the file cannot be opened: {0}")]
    Closed(#[from] ChangeError),
    /// The program did not start, or the disk has a problem.
    #[error("the file cannot be read: {0}")]
    Unreadable(#[from] io::Error),
    /// It is something else, or damaged at its beginning.
    #[error("there is nothing to play in this file")]
    Nothing,
    /// The installed `ffmpeg` was built without what this film needs.
    #[error("the installed ffmpeg cannot read the format {0}")]
    Unknown(String),
    /// It looks like a film, but nothing came of it.
    #[error("the file is damaged")]
    Damaged,
}

/// The installed `ffmpeg`. Blocks for a moment.
#[must_use]
pub fn decoder() -> Option<Arc<dyn Decoder>> {
    static FOUND: OnceLock<Ffmpeg> = OnceLock::new();
    #[cfg(any(test, feature = "test-support"))]
    if let Some(made_up) = crate::testing::decoder() {
        return Some(made_up);
    }
    if FOUND.get().is_none() {
        // It may be installed while Onyx runs, so only success is kept.
        let _ = FOUND.set(Ffmpeg::installed()?);
    }
    let found = FOUND.get()?.clone();
    Some(Arc::new(found))
}

/// Whether this seems to be something to play, and there is a program for it. Blocks.
///
/// The name decides, since asking `ffprobe` about each file would take too long. Whoever
/// opens it finds out the truth.
#[must_use]
pub fn plays(path: &AbsPath) -> bool {
    let Some(name) = path.name() else {
        return false;
    };
    let has_ending = |endings: &[&str]| {
        let ending = Path::new(name.as_os_str()).extension();
        ending.is_some_and(|it| endings.iter().any(|ending| it.eq_ignore_ascii_case(ending)))
    };
    let seems = match category_by_name(&name) {
        // Only notes, and no sound.
        Category::Audio => !has_ending(&["mid", "midi"]),
        Category::Video => true,
        // Recordings of the television are called like programs in TypeScript.
        Category::Code => {
            has_ending(&["ts", "mts"]) && open_file(path).is_ok_and(|file| is_transport(&file))
        }
        Category::Folder
        | Category::Image
        | Category::Document
        | Category::Archive
        | Category::Other => false,
    };
    seems && decoder().is_some()
}

/// Whether the name promises music. Nobody has looked into the file yet.
#[must_use]
pub fn is_called_music(path: &AbsPath) -> bool {
    path.name()
        .is_some_and(|name| category_by_name(&name) == Category::Audio)
}

/// Those have the same sign at the start of each packet.
fn is_transport(mut file: &File) -> bool {
    let mut start = [0; 188 * 2 + 1];
    // Cameras put the time before each packet, and that makes it longer.
    file.read_exact(&mut start).is_ok() && start[0] == 0x47 && start[188] == 0x47
        || file.rewind().is_ok()
            && file.read_exact(&mut start).is_ok()
            && start[4] == 0x47
            && start[196] == 0x47
}

impl Decoder for Ffmpeg {
    fn film(&self, path: &AbsPath) -> Result<Film, PlayError> {
        let told = self.describe(open_file(path)?, &probe::QUESTION)?;
        let film = probe::read(&told).ok_or(PlayError::Nothing)?;
        Ok(film)
    }

    fn open(&self, path: &AbsPath, film: &Film, request: Request) -> Result<Opened, PlayError> {
        let (before, after) = arguments(film, request).ok_or(PlayError::Nothing)?;
        let (running, output) = self.decode(open_file(path)?, &before, &after)?;
        Ok(Opened {
            output: Box::new(output),
            running: Box::new(running),
        })
    }
}

/// Whether the installed `ffmpeg` lacks what a film needs, after nothing came of it.
pub(crate) fn why_nothing(film: &Film) -> PlayError {
    let codec = match (&film.vision, film.sounds.first()) {
        (Some(vision), _) => &vision.codec,
        (None, Some(sound)) => &sound.codec,
        (None, None) => return PlayError::Nothing,
    };
    if codec.is_empty() {
        return PlayError::Damaged;
    }
    let list = Ffmpeg::installed().and_then(|it| it.list("-codecs").ok());
    match list {
        Some(list) if !can_decode(&String::from_utf8_lossy(&list), codec) => {
            PlayError::Unknown(codec.clone())
        }
        Some(_) | None => PlayError::Damaged,
    }
}

/// Each line has signs and a name, such as ` DEV.L. h264  H.264 / AVC`.
fn can_decode(list: &str, codec: &str) -> bool {
    let mut lines = list.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        Some((words.next()?, words.next()?))
    });
    lines.any(|(signs, name)| name == codec && signs.starts_with('D'))
}

fn arguments(film: &Film, request: Request) -> Option<(Vec<String>, Vec<String>)> {
    let (from, after): (_, Vec<_>) = match request {
        Request::Pictures { from, size } => {
            let vision = film.vision.as_ref()?;
            // Many files round the time of a picture, and exactly there it could be missed.
            let from = (from - vision.rate.time() / 3.0).max(0.0);
            (from, pictures(vision, size))
        }
        Request::Sound { from, track } => {
            let index = film.sounds.get(track)?.index;
            // Fills gaps, so that the count of samples always tells the time.
            let filter = format!("aresample={RATE}:async=1:first_pts=0");
            let all = ["-map", &format!("0:{index}"), "-af", &filter, "-ac", "2"];
            let form = ["-f", "f32le", "pipe:1"];
            (
                from,
                all.into_iter().chain(form).map(String::from).collect(),
            )
        }
    };
    // What comes before is decoded and thrown away, which costs a little time.
    let early = if film.jumps_loosely {
        EARLY.min(from)
    } else {
        0.0
    };
    let jump = |to: f64| ["-ss".to_owned(), format!("{to:.6}")];
    let before = jump(from - early).into();
    let rest = (early > 0.0).then(|| jump(early)).into_iter().flatten();
    Some((before, rest.chain(after).collect()))
}

fn pictures(vision: &Vision, size: Size) -> Vec<String> {
    let Rate { pictures, seconds } = vision.rate;
    let mut filter = format!(
        "fps=fps={pictures}/{seconds}:start_time=0,scale={}:{}:flags=bicubic",
        size.width(),
        size.height()
    );
    if vision.guess_colours {
        filter.push_str(":in_color_matrix=bt709");
    }
    let stream = format!("0:{}", vision.index);
    let all = ["-map", &stream, "-vf", &filter, "-pix_fmt", "bgra"];
    let form = ["-f", "rawvideo", "pipe:1"];
    all.into_iter().chain(form).map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_formats_are_noticed() {
        let list = "Codecs:\n D..... = Decoding supported\n -------\n DEV.L. h264  H.264\n \
                    .EV.L. hevc  H.265\n";
        assert!(can_decode(list, "h264"));
        assert!(!can_decode(list, "hevc") && !can_decode(list, "vp9"));
    }

    #[test]
    fn recordings_of_the_television_are_no_programs() {
        let tree = onyx_testkit::Tree::new(&[]);
        let has = |content: &[u8]| {
            tree.write_bytes("a.ts", content);
            is_transport(&File::open(tree.at("a.ts")).unwrap())
        };
        let mut packets = vec![0; 1000];
        (packets[0], packets[188]) = (0x47, 0x47);
        assert!(has(&packets));
        packets.splice(0..0, [0; 4]);
        packets.insert(192, 0);
        (packets[4], packets[196]) = (0x47, 0x47);
        assert!(has(&packets));
        assert!(!has(b"Greeting = 1"));
    }
}
