//! Makes a new archive.
//!
//! What goes in are files of the user, so this needs no helper: nothing here has to be
//! understood, only read. Files can change meanwhile, or not be readable, and then the user
//! has to know, since they may delete the originals afterwards.

use std::cell::{Cell, RefCell};
use std::io::{self, BufWriter};
use std::ops::ControlFlow;

use onyx_core::{AbsPath, NonEmpty};
use onyx_fs::{ChangeError, NewFile};

use crate::{Recipe, Shape, Strength};

mod gather;
mod seven;
mod source;
mod tar;
mod zip;

use gather::{Thing, gather};
pub use gather::{common_folder, suggested_name};

const BUFFER: usize = 256 << 10;

/// Whoever wants an archive made.
pub trait Packer {
    /// Asked before each step. May wait.
    fn go_on(&self) -> ControlFlow<()>;
    /// Said once: so many things, with so many bytes in them, will go in.
    fn expect(&mut self, things: u64, bytes: u64);
    /// So much more is in the archive, and this was worked on.
    fn done(&mut self, at: &AbsPath, things: u64, bytes: u64);
    /// Something was left out or is not whole. The words name it.
    fn problem(&mut self, words: String);
}

/// Why there is no archive.
#[derive(Debug, thiserror::Error)]
pub enum PackError {
    /// It cannot be written.
    #[error(transparent)]
    Write(#[from] ChangeError),
    /// None of the files could be read.
    #[error("there is nothing that could be put into it")]
    Nothing,
    /// Nobody wants it any more.
    #[error("it was stopped")]
    Stopped,
}

/// Packs `items` with everything in them into a new file. `avoid` is a folder that is left
/// out wherever it lies: the one where the archive is made.
///
/// # Errors
///
/// Fails when there is no use in the archive. Then there is no file either.
pub fn pack(
    items: &NonEmpty<AbsPath>,
    file: &AbsPath,
    avoid: &AbsPath,
    recipe: &Recipe,
    packer: &mut dyn Packer,
) -> Result<(), PackError> {
    let desk = Desk {
        packer: RefCell::new(packer),
        stopped: Cell::new(false),
    };
    let things = gather(items, avoid, &desk).ok_or(PackError::Stopped)?;
    if things.is_empty() {
        return Err(PackError::Nothing);
    }
    let bytes = things.iter().map(Thing::size).sum();
    desk.packer.borrow_mut().expect(things.len() as u64, bytes);
    let file = BufWriter::with_capacity(BUFFER, NewFile::create(file, None)?);
    let strength = recipe.strength;
    let written = match &recipe.shape {
        Shape::Zip { password } => zip::write(file, &things, password.as_ref(), strength, &desk),
        Shape::SevenZip { password } => {
            seven::write(file, &things, password.as_ref(), strength, &desk)
        }
        Shape::TarZstd => tar::zstd(file, &things, strength, &desk),
        Shape::TarGzip => tar::gzip(file, &things, strength, &desk),
    };
    let file = written.and_then(|file| file.into_inner().map_err(io::IntoInnerError::into_error));
    match file {
        _ if desk.stopped.get() => Err(PackError::Stopped),
        Ok(file) => {
            file.finish(None);
            Ok(())
        }
        Err(error) => Err(ChangeError::from(error).into()),
    }
}

/// How many threads may work on it. The user has other things to do on this computer.
fn threads() -> u32 {
    let all = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    u32::try_from(all / 2).unwrap_or(1).clamp(1, 4)
}

/// For zip and gzip, which pack in the same way.
const fn deflate_level(strength: Strength) -> u32 {
    match strength {
        Strength::Fast => 1,
        Strength::Normal => 6,
        Strength::Small => 9,
    }
}

/// What everybody who works on the archive shares.
struct Desk<'p> {
    packer: RefCell<&'p mut dyn Packer>,
    /// The libraries know only errors, so this tells whether one was no error.
    stopped: Cell<bool>,
}

impl Desk<'_> {
    /// Waits while the job is paused.
    fn go_on(&self) -> io::Result<()> {
        if self.packer.borrow().go_on().is_break() {
            self.stopped.set(true);
            return Err(io::Error::other("stopped"));
        }
        Ok(())
    }

    fn done(&self, at: &AbsPath, things: u64, bytes: u64) {
        self.packer.borrow_mut().done(at, things, bytes);
    }

    fn left_out(&self, name: &str, why: impl std::fmt::Display) {
        self.tell(format!("“{name}” was left out: {why}"));
    }

    fn tell(&self, words: String) {
        self.packer.borrow_mut().problem(words);
    }
}

#[cfg(test)]
mod tests;
