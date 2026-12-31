//! [`Reading`]: an archive that is being read, from the side of the app.
//!
//! A hostile archive may have taken over the helper. So everything it says is checked here:
//! names, the order of its messages, and that no file is longer than it was said to be.

use std::time::Duration;

use onyx_core::{AbsPath, ByteSize, Permissions};
use onyx_fs::open_file;
use onyx_platform::confined::{Patience, Program, Stream};

use crate::choice::Only;
use crate::path::shown;
use crate::wire::{Head, Message, Meta, Request, What};
use crate::{
    ArchivePath, Choice, Encoding, Entry, Format, Kind, LeftOut, NameError, ReadError, helper,
};

/// How long nothing may come. The helper says how far it is many times a second.
const SILENCE: Duration = Duration::from_mins(1);

/// Bits that say who may do what, without those that run a program as somebody else.
const RIGHTS: u32 = 0o777;

/// Opens what is locked. It has no `Debug`, so that it cannot get into a log.
#[derive(Clone)]
pub struct Password(String);

impl Password {
    /// Takes what the user typed.
    #[must_use]
    pub const fn new(text: String) -> Self {
        Self(text)
    }

    pub(crate) fn text(&self) -> &str {
        &self.0
    }
}

/// What to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish<'a> {
    /// Only what there is.
    List,
    /// Everything, files with their content.
    Content,
    /// The same, but only of these.
    Only(&'a Choice),
}

/// What came out of an archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// Something in it. If the content is wanted, that of a file follows, and ends with
    /// [`Self::Whole`] or [`Self::Damaged`].
    Entry(Entry),
    /// Something that cannot be used. Its content is passed over.
    LeftOut(LeftOut),
    /// The next bytes of the file.
    Content(Vec<u8>),
    /// All of the file came.
    Whole,
    /// The file came only in part, or with faults.
    Damaged,
    /// So many bytes of the archive were read.
    Read(ByteSize),
}

/// What the helper is in the middle of.
#[derive(Clone, Copy, Debug)]
enum Open {
    Nothing,
    /// The content of a file.
    File {
        /// How much may still come, if that is known.
        left: Option<u64>,
        /// It was left out, so nobody waits for its content.
        passed: bool,
    },
}

/// An archive that is being read. Dropping it ends that.
#[derive(Debug)]
pub struct Reading {
    stream: Stream,
    head: Head,
    /// Whether content follows files.
    content: bool,
    only: Option<Only>,
    open: Open,
}

impl Reading {
    /// Begins to read. Blocks until it is clear what the archive is. `encoding` is for
    /// names in a zip, if the guess was wrong. On Linux this has to be called on the thread
    /// that reads on, as the helper ends with it.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read, or is no archive.
    pub fn start(
        path: &AbsPath,
        wish: Wish<'_>,
        password: Option<&Password>,
        encoding: Option<Encoding>,
        given_up: &dyn Fn() -> bool,
    ) -> Result<Self, ReadError> {
        let program = helper::program().map_err(ReadError::NoHelper)?;
        Self::with(&program, path, wish, password, encoding, given_up)
    }

    pub(crate) fn with(
        program: &Program,
        path: &AbsPath,
        wish: Wish<'_>,
        password: Option<&Password>,
        encoding: Option<Encoding>,
        given_up: &dyn Fn() -> bool,
    ) -> Result<Self, ReadError> {
        let file = open_file(path)?;
        // `log.txt` out of `log.txt.gz`.
        let alone = path.as_path().file_stem().unwrap_or_default();
        let (content, only) = match wish {
            Wish::List => (false, None),
            Wish::Content => (true, None),
            Wish::Only(choice) => (true, Some(choice.only())),
        };
        let request = Request {
            content,
            password: password.map(|it| it.0.clone()),
            encoding: encoding.map(|it| it.label().to_owned()),
            alone: alone.as_encoded_bytes().to_vec(),
            only,
        };
        // Fails only for types that this has none of.
        let bytes = serde_json::to_vec(&request).unwrap_or_default();
        let mut stream = Stream::start(program, &file, &bytes)?;
        let head = loop {
            let message = stream.next(patience(given_up))?;
            match message.as_deref().and_then(Message::parse) {
                Some(Message::Head(head)) => break head,
                Some(Message::Read(_)) => {}
                Some(Message::Trouble(trouble)) => return Err(trouble.into()),
                _ => return Err(ReadError::Harmful),
            }
        };
        Ok(Self {
            stream,
            head,
            content,
            only: request.only,
            open: Open::Nothing,
        })
    }

    /// What kind of archive it is.
    #[must_use]
    pub const fn format(&self) -> Format {
        self.head.format
    }

    /// How names were read. `None` if there was nothing to guess.
    #[must_use]
    pub fn encoding(&self) -> Option<Encoding> {
        self.head.encoding.as_deref().and_then(Encoding::parse)
    }

    /// Waits for what comes next, or returns `None` at the end.
    ///
    /// # Errors
    ///
    /// Fails when nothing more can be read. What came before is right all the same, except
    /// for a file whose end did not come.
    pub fn next(&mut self, given_up: &dyn Fn() -> bool) -> Result<Option<Found>, ReadError> {
        loop {
            let Some(message) = self.stream.next(patience(given_up))? else {
                return match self.open {
                    Open::Nothing => Ok(None),
                    Open::File { .. } => Err(ReadError::Harmful),
                };
            };
            let message = Message::parse(&message).ok_or(ReadError::Harmful)?;
            if let Some(found) = self.take(message)? {
                return Ok(Some(found));
            }
        }
    }

    /// `None` if nobody needs to know.
    fn take(&mut self, message: Message<'_>) -> Result<Option<Found>, ReadError> {
        match (message, self.open) {
            (Message::Read(bytes), _) => Ok(Some(Found::Read(ByteSize::new(bytes)))),
            (Message::Trouble(trouble), _) => Err(trouble.into()),
            (Message::Entry(meta, name, target), Open::Nothing) => {
                let found = parse(&meta, name, target);
                if let (Some(only), Some(Found::Entry(entry))) = (&self.only, &found)
                    && !only.takes(&entry.path)
                {
                    return Err(ReadError::Harmful);
                }
                if let What::File(size) = meta.what
                    && self.content
                {
                    let passed = !matches!(found, Some(Found::Entry(_)));
                    self.open = Open::File { left: size, passed };
                }
                Ok(found)
            }
            (Message::Content(part), Open::File { left, passed }) => {
                let less = |left: u64| left.checked_sub(part.len() as u64);
                // Whoever made room for it counts on that size.
                let left = left.map(|left| less(left).ok_or(ReadError::Harmful));
                let left = left.transpose()?;
                self.open = Open::File { left, passed };
                Ok((!passed).then(|| Found::Content(part.to_vec())))
            }
            (end @ (Message::Whole | Message::Damaged), Open::File { left, passed }) => {
                self.open = Open::Nothing;
                let is_whole = end == Message::Whole && left.unwrap_or(0) == 0;
                let found = if is_whole {
                    Found::Whole
                } else {
                    Found::Damaged
                };
                Ok((!passed).then_some(found))
            }
            (Message::Head(_), _)
            | (Message::Entry(..), Open::File { .. })
            | (Message::Content(_) | Message::Whole | Message::Damaged, Open::Nothing) => {
                Err(ReadError::Harmful)
            }
        }
    }
}

const fn patience(given_up: &dyn Fn() -> bool) -> Patience<'_> {
    Patience {
        time: SILENCE,
        given_up,
    }
}

/// `None` for the archive itself, which many a tar names.
fn parse(meta: &Meta, name: &[u8], target: &[u8]) -> Option<Found> {
    let path = match ArchivePath::parse(name) {
        Ok(path) => path,
        Err(NameError::Empty) if meta.what == What::Folder => return None,
        Err(why) => {
            let name = shown(name);
            return Some(Found::LeftOut(LeftOut { name, why }));
        }
    };
    let kind = match meta.what {
        What::File(size) => Kind::File {
            size: size.map(ByteSize::new),
        },
        What::Folder => Kind::Folder,
        What::Link => Kind::Link {
            target: Some(target.to_vec()),
        },
        What::BlindLink => Kind::Link { target: None },
        What::SameAs => Kind::SameAs(target.to_vec()),
        What::Special => Kind::Special,
    };
    let mode = meta.mode.map(|mode| mode & RIGHTS);
    Some(Found::Entry(Entry {
        path,
        kind,
        modified: meta.modified.and_then(crate::entry::Stamp::time),
        permissions: mode.map(Permissions::from_mode),
        locked: meta.locked,
    }))
}

#[cfg(test)]
mod tests;
