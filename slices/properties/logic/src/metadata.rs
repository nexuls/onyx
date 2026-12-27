//! What a file says about its own content: the camera of a photo, the artist of a song,
//! the pages of a document (PRP-10).
//!
//! The files may come from anywhere, so a library may stumble over one. The work has a
//! thread of its own, which such a file can end without harm to the rest. What cannot be
//! understood is left out, since most files say nothing at all.

use std::convert::Infallible;
use std::io;
use std::time::{Duration, SystemTime};

use jiff::civil::DateTime;
use onyx_core::{AbsPath, Category, EntryKind, LinkTarget};
use onyx_jobs::Job;

use crate::Facts;

mod document;
mod media;
mod picture;

/// Longer texts are cut. Some programs keep whole histories in a field.
const LONGEST: usize = 300;

/// What sort of content a file has, which decides who reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    /// A photo or a drawing.
    Picture,
    /// Music or speech.
    Audio,
    /// A film.
    Video,
    /// Pages.
    Pdf,
    /// Letters only.
    Text,
}

/// One thing that a file says about its content.
#[derive(Clone, Debug, PartialEq)]
pub enum Detail {
    /// Its own name, which is often better than that of the file.
    Title(String),
    /// Who sings or plays.
    Artist(String),
    /// Who wrote it, or took it.
    Author(String),
    /// What the song is on.
    Album(String),
    /// Its place on the album.
    Track(u32),
    /// When the song came out.
    Year(u16),
    /// The kind of music.
    Genre(String),
    /// What it is about.
    Description(String),
    /// Who has the rights.
    Copyright(String),
    /// In points. A photo as it is shown, a film as it is stored.
    Dimensions {
        /// From left to right.
        width: u64,
        /// From top to bottom.
        height: u64,
    },
    /// How long it plays.
    Length(Duration),
    /// How many thousand bits a second takes.
    BitRate(u32),
    /// How often a second the sound was measured.
    SampleRate(u32),
    /// How many there are: two for stereo.
    Channels(u8),
    /// When a photo was taken, by the clock of the camera, which knows no time zone.
    Taken(DateTime),
    /// When a film or a document was made.
    Made(SystemTime),
    /// What took it.
    Camera(String),
    /// What was in front of the camera.
    Lens(String),
    /// The number behind `f/`.
    Aperture(f64),
    /// In seconds.
    Exposure(f64),
    /// The ISO number.
    Sensitivity(u32),
    /// In millimetres.
    FocalLength(f64),
    /// Where on earth, in degrees. North and east are above zero.
    Place {
        /// From south to north.
        latitude: f64,
        /// From west to east.
        longitude: f64,
    },
    /// What wrote the file.
    Program(String),
    /// How many there are.
    Pages(u32),
    /// How many there are.
    Lines(u64),
    /// How many there are.
    Words(u64),
    /// How many there are.
    Letters(u64),
}

impl Facts {
    /// What the content of the only file is, if it is of a sort that says something.
    #[must_use]
    pub fn content(&self) -> Option<Content> {
        let item = self.single()?;
        let (EntryKind::File { .. } | EntryKind::Link(LinkTarget::File { .. })) = item.entry.kind
        else {
            return None;
        };
        let kind = self.kind.as_ref().map(|kind| kind.name.as_str());
        of_type(kind.unwrap_or_default()).or_else(|| {
            let name = item.path.as_path();
            let is_pdf = name
                .extension()
                .is_some_and(|end| end.eq_ignore_ascii_case("pdf"));
            match item.entry.category {
                Category::Image => Some(Content::Picture),
                Category::Audio => Some(Content::Audio),
                Category::Video => Some(Content::Video),
                Category::Document if is_pdf => Some(Content::Pdf),
                // What turns out to be no text says nothing then.
                Category::Document | Category::Code => Some(Content::Text),
                Category::Folder | Category::Archive | Category::Other => None,
            }
        })
    }
}

fn of_type(kind: &str) -> Option<Content> {
    match kind.split_once('/')? {
        ("image", _) => Some(Content::Picture),
        ("audio", _) => Some(Content::Audio),
        ("video", _) => Some(Content::Video),
        ("application", "pdf") => Some(Content::Pdf),
        ("text", _) => Some(Content::Text),
        _ => None,
    }
}

/// Tells everything at the end. Fails only if the file cannot be read at all.
pub type MetadataJob = Job<Infallible, Infallible, Infallible, io::Result<Vec<Detail>>>;

/// Begins to read what a file says about itself. A link is followed.
#[must_use]
pub fn metadata(file: AbsPath, content: Content) -> MetadataJob {
    Job::start("onyx-metadata", move |_| read(&file, content))
}

fn read(file: &AbsPath, content: Content) -> io::Result<Vec<Detail>> {
    let path = file.as_path();
    // Opening a pipe would wait until somebody writes into it.
    if !std::fs::metadata(path)?.is_file() {
        return Err(io::Error::other("it is not an ordinary file"));
    }
    // The libraries say in many ways that there is nothing. This one is for the user.
    drop(std::fs::File::open(path)?);
    Ok(match content {
        Content::Picture => picture::read(path),
        Content::Audio => media::audio(path),
        Content::Video => media::video(path),
        Content::Pdf => document::pdf(path),
        Content::Text => document::text(path),
    })
}

/// A text from a file, fit for one line. `None` if nothing is left.
fn line(text: &str) -> Option<String> {
    let words = text.split(|letter: char| letter.is_whitespace() || letter.is_control());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    let text = words.join(" ");
    let cut = text.char_indices().nth(LONGEST);
    match cut {
        Some((end, _)) => Some(format!("{}…", &text[..end])),
        None => (!text.is_empty()).then_some(text),
    }
}

#[cfg(test)]
mod tests;
