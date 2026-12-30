//! [`Original`]: what was moved to another volume and still has to go here.
//!
//! Time passes between the copy and this step, because all of a folder arrives
//! before any of it is removed. If someone writes to the file meanwhile, that is
//! only here. Size and time show it, except for two writes in one tick of the
//! clock, so a file that was new when it was copied is compared with its copy.
//! For all others that cannot happen, and large files are not read twice.

use std::fs::{self, OpenOptions};
use std::io::Read;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use onyx_core::AbsPath;

use super::content::open;
use super::{ChangeError, Stamp};

/// How old the last write has to be for the next one to get another time. A tick
/// takes two seconds on FAT. The rest is for servers whose clock is a bit off.
const SETTLED: Duration = Duration::from_secs(10);

/// How much is compared between two looks at whether to go on.
const CHUNK: u64 = 1 << 20;

/// The source of a complete copy.
#[derive(Clone, Debug)]
pub struct Original {
    path: AbsPath,
    stamp: Stamp,
    proof: Proof,
}

/// What shows, besides the stamp, that the copy has everything.
#[derive(Clone, Debug)]
enum Proof {
    /// Nothing more is needed.
    Stamp,
    /// It has the same content as this copy.
    SameAs(AbsPath),
    /// It is a link that still leads there.
    LeadsTo(PathBuf),
}

impl Original {
    /// `began` is a moment before the first byte was read.
    pub(super) fn file(path: &AbsPath, stamp: Stamp, copy: &AbsPath, began: SystemTime) -> Self {
        let proof = if is_settled(stamp.modified(), began) {
            Proof::Stamp
        } else {
            Proof::SameAs(copy.clone())
        };
        let path = path.clone();
        Self { path, stamp, proof }
    }

    pub(super) fn link(path: &AbsPath, stamp: Stamp, leads_to: PathBuf) -> Self {
        let (path, proof) = (path.clone(), Proof::LeadsTo(leads_to));
        Self { path, stamp, proof }
    }

    /// Where it lies.
    #[must_use]
    pub const fn path(&self) -> &AbsPath {
        &self.path
    }

    /// Removes it, but only if the copy has everything that is in it. May have to
    /// read both, and asks `go_on` meanwhile.
    ///
    /// # Errors
    ///
    /// Fails when it has changed, when it was stopped, or when the system
    /// refuses. It is still there then.
    #[allow(clippy::disallowed_methods, reason = "removes only what the copy has")]
    pub fn remove(self, go_on: &mut dyn FnMut() -> ControlFlow<()>) -> Result<(), ChangeError> {
        self.check_stamp()?;
        let is_same = match &self.proof {
            Proof::Stamp => true,
            Proof::SameAs(copy) => is_same(&self.path, copy, go_on)?,
            Proof::LeadsTo(target) => fs::read_link(self.path.as_path())? == *target,
        };
        if !is_same {
            return Err(ChangeError::Changed);
        }
        // Comparing may have taken a while.
        self.check_stamp()?;
        Ok(fs::remove_file(self.path.as_path())?)
    }

    fn check_stamp(&self) -> Result<(), ChangeError> {
        let is_unchanged = Stamp::of(&self.path)?.is_unchanged(&self.stamp);
        is_unchanged.then_some(()).ok_or(ChangeError::Changed)
    }
}

/// Whether every write after `began` shows in the time of the file.
fn is_settled(modified: Option<SystemTime>, began: SystemTime) -> bool {
    // A time in the future says nothing, and gives no age.
    let age = modified.and_then(|modified| began.duration_since(modified).ok());
    age.is_some_and(|age| age >= SETTLED)
}

fn is_same(
    one: &AbsPath,
    other: &AbsPath,
    go_on: &mut dyn FnMut() -> ControlFlow<()>,
) -> Result<bool, ChangeError> {
    let open = |path: &AbsPath| open(path.as_path(), OpenOptions::new().read(true));
    let (mut one, mut other) = (open(one)?, open(other)?);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    loop {
        if go_on().is_break() {
            return Err(ChangeError::Stopped);
        }
        left.clear();
        right.clear();
        (&mut one).take(CHUNK).read_to_end(&mut left)?;
        (&mut other).take(CHUNK).read_to_end(&mut right)?;
        if left != right {
            return Ok(false);
        }
        if left.is_empty() {
            return Ok(true);
        }
    }
}

#[cfg(test)]
mod tests;
