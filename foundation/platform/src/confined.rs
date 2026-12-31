//! A process of its own for reading files that nobody has checked (PRV-09).
//!
//! A broken file can make a library use up the stack or the memory, which ends the whole
//! process, and a hostile one may do worse. So Onyx starts itself again as a helper that
//! gets one opened file at a time, and gives bytes back. It can end without harm to the
//! app, and holds nothing that is worth taking. Decision 0013 has the reasons.
//!
//! This module knows nothing about what is read. On Linux one helper answers many times
//! and locks itself in. Elsewhere there is one for each file, with a time limit only.
//! Answers without a known end come through a [`Stream`], from a helper for that alone.

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod lock;
#[cfg(any(not(target_os = "linux"), test))]
mod portable;
mod stream;
#[cfg(test)]
mod tests;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(not(target_os = "linux"))]
use portable as system;

pub use stream::{LARGEST_PIECE, Outlet, Stream, serve_stream};

/// The longest request, and the longest [`Reply::head`].
const LONGEST: usize = 64 << 10;

/// How often a waiting app looks whether the answer is still wanted. Work that takes
/// less is finished in any case, as a new helper would cost more.
const GLANCE: Duration = Duration::from_millis(100);

/// Starting has nothing to do with the file, and may take long on a busy computer.
const START: Duration = Duration::from_secs(20);

/// Stands before an answer on the standard output. A library may have written something of
/// its own before.
const MARK: &[u8] = b"\x01onyx helper answers\x02";

/// A helper that ends together with whoever waits for it.
#[derive(Debug)]
struct Kept(Child);

impl Drop for Kept {
    fn drop(&mut self) {
        // Fails only when it has ended already.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// What to start as a helper.
#[derive(Clone, Debug)]
pub struct Program {
    path: PathBuf,
    arguments: Vec<OsString>,
}

impl Program {
    /// The running program, with arguments that make it call [`serve`] before all else.
    ///
    /// # Errors
    ///
    /// Fails when the system does not say what is running.
    pub fn this(arguments: &[&str]) -> io::Result<Self> {
        // Still leads to the same program after an update has replaced the file.
        let path = if cfg!(target_os = "linux") {
            PathBuf::from("/proc/self/exe")
        } else {
            std::env::current_exe()?
        };
        let arguments = arguments.iter().map(OsString::from).collect();
        Ok(Self { path, arguments })
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.path);
        // What a library writes when it breaks down is of no use to anybody.
        command.args(&self.arguments).stderr(Stdio::null());
        command
    }
}

/// What a helper may use. Only Linux enforces this so far.
#[derive(Clone, Debug)]
pub struct Limits {
    /// Bytes of memory, the program itself included.
    pub memory: u64,
    /// Bytes of a [`Reply::body`].
    pub answer: u64,
    /// Folders that it may read, for example those with fonts. All else is closed to it.
    pub readable: Vec<PathBuf>,
}

/// The answer of a helper. It comes from a process that may have been taken over, so its
/// content has to be parsed like that of any file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    /// Says what the body is. At most 64 KiB.
    pub head: Vec<u8>,
    /// May be large, for example the pixels of a picture.
    pub body: Vec<u8>,
}

/// How long to wait for an answer.
#[derive(Clone, Copy)]
pub struct Patience<'a> {
    /// The helper is ended after this time.
    pub time: Duration,
    /// Whether nobody wants the answer any more.
    pub given_up: &'a dyn Fn() -> bool,
}

/// Why there is no answer.
#[derive(Debug, thiserror::Error)]
pub enum AskError {
    /// Says nothing about the file.
    #[error("the helper could not be started: {0}")]
    NotStarted(#[source] io::Error),
    /// Most likely because of the file.
    #[error("the helper broke down")]
    Died,
    /// The file is too much work, or never ends.
    #[error("the helper took too long")]
    Late,
    /// [`Patience::given_up`] said so.
    #[error("the answer is no longer wanted")]
    GivenUp,
}

/// The app's side of a helper. It starts when it is first needed, and again after its end.
#[derive(Debug)]
pub struct Confined(system::Confined);

impl Confined {
    /// Bodies with more than `answer` bytes are refused.
    #[must_use]
    pub fn new(program: Program, answer: u64) -> Self {
        Self(system::Confined::new(program, answer))
    }

    /// Sends an opened file and a request of at most 64 KiB, and waits. The file should be
    /// open for reading only, since the helper can do with it what we can.
    ///
    /// # Errors
    ///
    /// Fails when no answer came. The helper is gone then, and the next call starts another.
    pub fn ask(
        &mut self,
        file: &File,
        request: &[u8],
        patience: Patience<'_>,
    ) -> Result<Reply, AskError> {
        self.0.ask(file, request, patience)
    }

    /// Ends the helper to free its memory.
    pub fn rest(&mut self) {
        self.0.rest();
    }
}

/// The helper's side: locks itself in, and answers until the app is gone. Files are given
/// at their beginning.
///
/// It has to be called at the very start of the program, before there are other threads.
pub fn serve(limits: &Limits, answer: impl FnMut(File, &[u8]) -> Reply) {
    system::serve(limits, answer);
}

/// Where fonts are installed, for [`Limits::readable`]. Some of them may not exist.
#[must_use]
pub fn font_folders() -> Vec<PathBuf> {
    let shared: &[&str] = if cfg!(target_os = "linux") {
        &["/usr/share/fonts", "/usr/local/share/fonts"]
    } else if cfg!(target_os = "macos") {
        &["/Library/Fonts", "/System/Library/Fonts"]
    } else {
        &["C:\\Windows\\Fonts"]
    };
    let own: &[&str] = if cfg!(target_os = "linux") {
        &[".local/share/fonts", ".fonts"]
    } else if cfg!(target_os = "macos") {
        &["Library/Fonts"]
    } else {
        &["AppData\\Local\\Microsoft\\Windows\\Fonts"]
    };
    let home = std::env::home_dir();
    let own = home
        .iter()
        .flat_map(|home| own.iter().map(|it| home.join(it)));
    shared.iter().map(PathBuf::from).chain(own).collect()
}

/// Waits in short steps. `step` waits for at most the given time, and returns what came.
fn wait<T>(
    patience: Patience<'_>,
    mut step: impl FnMut(Duration) -> Result<Option<T>, AskError>,
) -> Result<T, AskError> {
    let start = Instant::now();
    loop {
        let left = patience.time.saturating_sub(start.elapsed());
        if let Some(found) = step(left.min(GLANCE))? {
            return Ok(found);
        }
        if left.is_zero() {
            return Err(AskError::Late);
        }
        if (patience.given_up)() {
            return Err(AskError::GivenUp);
        }
    }
}
