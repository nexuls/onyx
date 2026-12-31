//! [`Unpacked`]: the content of a RAR, as it comes from the thread that unpacks it.

use std::cell::Cell;
use std::io::{self, Read, Write};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;

use rars::{Archive, ArchiveMember, Error, ExtractionDecision, ExtractionErrorAction};

use super::super::teller::Teller;
use super::{options, trouble};
use crate::Trouble;
use crate::wire::PART;

/// How many parts may wait for the app.
const WAITING: usize = 4;

/// What to do with the content of a member.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Unpack {
    Send,
    /// Files that are packed together need those before them.
    PassOver,
    Leave,
}

/// What the thread says.
enum Said {
    Part(Vec<u8>),
    /// All of a file was there, and its checksum right.
    Whole,
    Failed(Trouble),
    /// It works on what nobody wants, and is through with so many more bytes of the archive.
    Passed(u64),
}

/// Reads as the content of one member. After its end comes the next, with [`Self::begin`].
pub(super) struct Unpacked<'t, 'o> {
    said: Receiver<Said>,
    teller: &'t Teller<'o>,
    part: Vec<u8>,
    /// How much of the part was read.
    done: usize,
    is_whole: bool,
    /// Why the rest of this member cannot be read.
    pub(super) trouble: Option<Trouble>,
}

impl<'t, 'o> Unpacked<'t, 'o> {
    /// Starts the thread. The plan says for each member what to do, and how long it is in the
    /// archive.
    pub(super) fn start(
        archive: Archive,
        plan: Vec<(Unpack, u64)>,
        password: Option<Vec<u8>>,
        teller: &'t Teller<'o>,
    ) -> Self {
        let (says, said) = sync_channel(WAITING);
        // Without the thread nothing is ever said, and all is damaged. It needs no end of its
        // own, since the process ends when everything was told.
        let _ = thread::Builder::new().spawn(move || {
            run(&archive, plan, password.as_deref(), &says);
        });
        Self {
            said,
            teller,
            part: Vec::new(),
            done: 0,
            is_whole: false,
            trouble: None,
        }
    }

    /// Waits for the next member, and says what is wrong with it if that is known so soon.
    pub(super) fn begin(&mut self) -> Option<Trouble> {
        (self.is_whole, self.trouble) = (false, None);
        (self.part, self.done) = (Vec::new(), 0);
        self.wait();
        self.trouble
    }

    fn wait(&mut self) {
        loop {
            match self.said.recv() {
                Ok(Said::Part(part)) => (self.part, self.done) = (part, 0),
                Ok(Said::Whole) => self.is_whole = true,
                Ok(Said::Failed(trouble)) => self.trouble = Some(trouble),
                Ok(Said::Passed(bytes)) => {
                    self.teller.count(bytes);
                    continue;
                }
                // A fault in one file can cost all that follow.
                Err(_) => self.trouble = Some(Trouble::Broken),
            }
            return;
        }
    }
}

impl Read for Unpacked<'_, '_> {
    fn read(&mut self, room: &mut [u8]) -> io::Result<usize> {
        while self.done == self.part.len() && !self.is_whole && self.trouble.is_none() {
            self.wait();
        }
        let length = (&self.part[self.done..]).read(room)?;
        self.done += length;
        if length == 0 && self.trouble.is_some() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(length)
    }
}

fn run(
    archive: &Archive,
    plan: Vec<(Unpack, u64)>,
    password: Option<&[u8]>,
    says: &SyncSender<Said>,
) {
    let mut left = plan.iter().filter(|(it, _)| *it == Unpack::Send).count();
    let mut plan = plan.into_iter();
    // Whether a fault is one of a member that somebody waits for, and whether it was told.
    let (is_awaited, is_told) = (Cell::new(false), Cell::new(false));
    let decide = |_: &ArchiveMember| {
        if left == 0 {
            return Ok(ExtractionDecision::Stop);
        }
        let (unpack, packed) = plan.next().unwrap_or((Unpack::Leave, 0));
        is_awaited.set(unpack == Unpack::Send);
        is_told.set(false);
        let says = says.clone();
        Ok(match unpack {
            Unpack::Leave => ExtractionDecision::Skip,
            Unpack::PassOver => ExtractionDecision::Extract(Box::new(Passer { says, packed })),
            Unpack::Send => {
                left -= 1;
                ExtractionDecision::Extract(Box::new(Sender(says)))
            }
        })
    };
    let after = |_: &ArchiveMember, error: &Error| {
        let goes_on = is_awaited.get() && says.send(Said::Failed(trouble(error))).is_ok();
        is_told.set(goes_on);
        Ok(if goes_on {
            ExtractionErrorAction::Continue
        } else {
            ExtractionErrorAction::Abort
        })
    };
    let result = archive.extract_with_control_and_errors(options(password), decide, after);
    if let Err(error) = result
        && !is_told.get()
    {
        // If nobody listens any more, that is fine.
        let _ = says.send(Said::Failed(trouble(&error)));
    }
}

/// Sends what is written. The library flushes when everything was there and right.
struct Sender(SyncSender<Said>);

impl Write for Sender {
    fn write(&mut self, content: &[u8]) -> io::Result<usize> {
        for part in content.chunks(PART) {
            say(&self.0, Said::Part(part.to_vec()))?;
        }
        Ok(content.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        say(&self.0, Said::Whole)
    }
}

/// Drops what is written, but says that there is progress, or the app would give up.
struct Passer {
    says: SyncSender<Said>,
    packed: u64,
}

impl Write for Passer {
    fn write(&mut self, content: &[u8]) -> io::Result<usize> {
        say(&self.says, Said::Passed(0))?;
        Ok(content.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        say(&self.says, Said::Passed(self.packed))
    }
}

fn say(says: &SyncSender<Said>, what: Said) -> io::Result<()> {
    let result = says.send(what);
    result.map_err(|_| io::ErrorKind::BrokenPipe.into())
}
