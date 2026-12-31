//! [`Source`]: a file that is being packed, and may change under our hands.

use std::fs::{File, Metadata};
use std::io::{self, Read};

use onyx_fs::open_file;

use super::Desk;
use super::gather::Thing;

/// What to do when a file ends too early.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Short {
    /// Its length is written already, so zeros have to follow.
    Fill,
    /// It just is shorter.
    End,
}

/// The content of a file. Gives exactly as much as there was when it was opened, or less if
/// that is allowed. Says what went wrong with it, and fails only when the work is stopped,
/// so that one bad file does not cost the whole archive.
pub(super) struct Source<'a, 'p> {
    desk: &'a Desk<'p>,
    thing: &'a Thing,
    file: File,
    before: Metadata,
    left: u64,
    short: Short,
    state: State,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Reading,
    /// Something was wrong with it. Only zeros follow.
    Lost,
    /// Its end was reached, and it was looked at once more.
    Over,
}

impl<'a, 'p> Source<'a, 'p> {
    /// Opens a file, or tells why that is not possible.
    pub(super) fn open(desk: &'a Desk<'p>, thing: &'a Thing, short: Short) -> Option<Self> {
        let opened = open_file(&thing.path).and_then(|file| {
            let before = file.metadata()?;
            Ok((file, before))
        });
        match opened {
            Ok((file, before)) => Some(Self {
                desk,
                thing,
                file,
                left: before.len(),
                before,
                short,
                state: State::Reading,
            }),
            Err(error) => {
                desk.left_out(&String::from_utf8_lossy(&thing.name), error);
                None
            }
        }
    }

    pub(super) fn size(&self) -> u64 {
        self.before.len()
    }

    /// After the last byte: whether somebody wrote to it.
    fn check(&mut self) {
        if self.state == State::Reading {
            let after = self.file.metadata();
            let same = after.is_ok_and(|after| {
                after.len() == self.before.len()
                    && after.modified().ok() == self.before.modified().ok()
            });
            if !same {
                self.tell("it changed while it was read");
            }
        }
        if self.state != State::Over {
            self.state = State::Over;
            self.desk.done(&self.thing.path, 1, 0);
        }
    }

    fn tell(&self, why: impl std::fmt::Display) {
        let name = String::from_utf8_lossy(&self.thing.name);
        self.desk
            .tell(format!("“{name}” may not be whole in the archive: {why}"));
    }

    fn lose(&mut self, why: impl std::fmt::Display) {
        self.tell(why);
        self.state = State::Lost;
        if self.short == Short::End {
            self.left = 0;
        }
    }
}

impl Read for Source<'_, '_> {
    fn read(&mut self, room: &mut [u8]) -> io::Result<usize> {
        if room.is_empty() {
            return Ok(0);
        }
        self.desk.go_on()?;
        let most = usize::try_from(self.left).unwrap_or(usize::MAX);
        let most = most.min(room.len());
        let room = &mut room[..most];
        while !room.is_empty() && self.state == State::Reading {
            match self.file.read(room) {
                Ok(0) => self.lose("it became shorter while it was read"),
                Ok(length) => {
                    self.left -= length as u64;
                    self.desk.done(&self.thing.path, 0, length as u64);
                    return Ok(length);
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => self.lose(error),
            }
        }
        if self.left == 0 {
            self.check();
            return Ok(0);
        }
        room.fill(0);
        self.left -= room.len() as u64;
        Ok(room.len())
    }
}
