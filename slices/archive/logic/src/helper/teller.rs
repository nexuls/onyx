//! [`Teller`]: says to the app what the helper finds, and how far it is.

use std::cell::{Cell, RefCell};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::time::{Duration, Instant};

use onyx_platform::confined::Outlet;

use crate::wire::{Head, LONGEST_NAME, Message, Meta, PART};
use crate::{Encoding, Format, Trouble};

/// How often the app hears how far it is. Whatever waits goes along.
const PACE: Duration = Duration::from_millis(50);

/// The way to the app. Without the app there is nothing to do, so the process ends when it
/// cannot be reached.
pub(super) struct Teller<'a> {
    outlet: RefCell<&'a mut Outlet>,
    read: Cell<u64>,
    /// Whether reading the file counts. Otherwise the content that is sent does.
    by_file: Cell<bool>,
    told: Cell<Instant>,
}

impl<'a> Teller<'a> {
    pub(super) fn new(outlet: &'a mut Outlet) -> Self {
        Self {
            outlet: RefCell::new(outlet),
            read: Cell::new(0),
            by_file: Cell::new(true),
            told: Cell::new(Instant::now()),
        }
    }

    /// The archive, so that reading it counts.
    pub(super) fn counted(&self, file: File) -> Counted<'_, 'a> {
        Counted { file, teller: self }
    }

    pub(super) fn head(&self, format: Format, encoding: Option<Encoding>) {
        let encoding = encoding.map(|it| it.label().to_owned());
        self.say(&Message::Head(Head { format, encoding }));
    }

    pub(super) fn entry(&self, meta: Meta, name: &[u8], target: &[u8]) {
        // The app refuses names that are too long, so it does not miss the end.
        let cut = |part: &'_ [u8]| part.len().min(LONGEST_NAME);
        let (name, target) = (&name[..cut(name)], &target[..cut(target)]);
        self.say(&Message::Entry(meta, name, target));
    }

    /// For a format that reads some parts again and again: from now on `content_of` counts.
    pub(super) fn count_content(&self) {
        self.by_file.set(false);
        self.read.set(0);
    }

    /// Like [`Self::content`], for a file that takes `packed` bytes of the archive.
    pub(super) fn content_of(&self, content: impl Read, packed: u64, size: u64) {
        let parts = Parts {
            content,
            teller: self,
            packed,
            size: size.max(1),
            sent: 0,
        };
        // It is told, and the next file does not depend on it.
        let _ = self.content(parts);
    }

    /// Sends the content of the file that was told last. An error is told as well, and
    /// returned, as the caller may know whether anything can follow.
    pub(super) fn content(&self, mut content: impl Read) -> io::Result<()> {
        let mut part = vec![0; PART];
        loop {
            match content.read(&mut part) {
                Ok(0) => {
                    self.say(&Message::Whole);
                    return Ok(());
                }
                Ok(length) => self.say(&Message::Content(&part[..length])),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => {
                    self.damaged();
                    return Err(error);
                }
            }
        }
    }

    pub(super) fn damaged(&self) {
        self.say(&Message::Damaged);
    }

    pub(super) fn trouble(&self, trouble: Trouble) {
        self.say(&Message::Trouble(trouble));
    }

    fn say(&self, message: &Message<'_>) {
        if message
            .send(|parts| self.outlet.borrow_mut().send(parts))
            .is_err()
        {
            std::process::exit(0);
        }
    }

    /// So much of the archive was read.
    pub(super) fn count(&self, bytes: u64) {
        self.read.set(self.read.get().saturating_add(bytes));
        if self.told.get().elapsed() >= PACE {
            self.told.set(Instant::now());
            self.say(&Message::Read(self.read.get()));
            if self.outlet.borrow_mut().flush().is_err() {
                std::process::exit(0);
            }
        }
    }
}

/// An archive whose reader is watched.
pub(super) struct Counted<'t, 'o> {
    file: File,
    teller: &'t Teller<'o>,
}

impl Read for Counted<'_, '_> {
    fn read(&mut self, room: &mut [u8]) -> io::Result<usize> {
        let length = self.file.read(room)?;
        let counts = self.teller.by_file.get();
        self.teller.count(if counts { length as u64 } else { 0 });
        Ok(length)
    }
}

/// Content of which every byte counts for its share of the archive.
struct Parts<'t, 'o, R> {
    content: R,
    teller: &'t Teller<'o>,
    packed: u64,
    size: u64,
    sent: u64,
}

impl<R: Read> Read for Parts<'_, '_, R> {
    fn read(&mut self, room: &mut [u8]) -> io::Result<usize> {
        let share = |sent: u64| {
            let part = u128::from(sent.min(self.size)) * u128::from(self.packed);
            u64::try_from(part / u128::from(self.size)).unwrap_or(self.packed)
        };
        let length = self.content.read(room)?;
        let before = share(self.sent);
        let after = share(self.sent.saturating_add(length as u64));
        self.sent = self.sent.saturating_add(length as u64);
        self.teller.count(after - before);
        Ok(length)
    }
}

impl Seek for Counted<'_, '_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.file.seek(to)
    }
}
