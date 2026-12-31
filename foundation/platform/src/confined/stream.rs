//! [`Stream`]: an answer in pieces, whose length nobody knows before.
//!
//! What is unpacked from an archive can be larger than the memory. So the helper sends it
//! through a pipe, which lets it wait while the app is still busy with what came before.
//!
//! Each stream has a helper of its own, which works the same way on every system:
//!
//! | Stream | Holds |
//! | --- | --- |
//! | standard input | the file |
//! | standard output | the pieces, each with its length before it |
//! | standard error | the request, to be *read*. Other programs of the user can see the arguments and variables of a process, and the request may hold a password |

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek as _, Write as _};
use std::process::Stdio;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::thread;

use super::{AskError, Kept, LONGEST, Limits, MARK, Patience, Program, START, wait};

/// The most bytes in one piece.
pub const LARGEST_PIECE: usize = 1 << 20;

/// Comes in place of a length after the last piece. Without it the helper broke down.
const END: u32 = u32::MAX;

/// How many pieces may wait for the app.
const WAITING: usize = 4;

/// What goes through the pipe at once.
const BUFFER: usize = 256 << 10;

enum Came {
    /// The helper is locked in and begins with the file.
    Started,
    Piece(Vec<u8>),
    End,
}

/// The app's side. Dropping it ends the helper.
#[derive(Debug)]
pub struct Stream {
    pieces: Receiver<Came>,
    is_over: bool,
    _helper: Kept,
}

impl Stream {
    /// Starts a helper for this file, and waits until it is ready. The file should be open
    /// for reading only, and for this call alone, since both sides share the place in it.
    ///
    /// On Linux the helper ends together with the thread that called this.
    ///
    /// # Errors
    ///
    /// Fails when there is no helper, which says nothing about the file.
    pub fn start(program: &Program, file: &File, request: &[u8]) -> Result<Self, AskError> {
        Self::try_start(program, file, request).map_err(AskError::NotStarted)
    }

    fn try_start(program: &Program, file: &File, request: &[u8]) -> io::Result<Self> {
        let (theirs, mut ours) = io::pipe()?;
        let mut child = {
            // Holds their end of the pipe. While it is open here, writing to a helper that
            // is gone would not fail.
            let mut command = program.command();
            command.stdin(file.try_clone()?).stdout(Stdio::piped());
            Kept(command.stderr(theirs).spawn()?)
        };
        let output = child.0.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?;
        ours.write_all(request)?;
        // The helper reads until there is no more.
        drop(ours);

        let (sender, pieces) = sync_channel(WAITING);
        thread::Builder::new()
            .name("onyx-stream".into())
            // An error means that the helper broke down, or that nobody listens any more.
            // Both are noticed by the end of the channel.
            .spawn(move || drop(receive(BufReader::with_capacity(BUFFER, output), &sender)))?;
        let mut stream = Self {
            pieces,
            is_over: false,
            _helper: child,
        };
        let patience = Patience {
            time: START,
            given_up: &|| false,
        };
        match stream.take(patience) {
            Ok(Came::Started) => Ok(stream),
            Err(AskError::Late) => Err(io::ErrorKind::TimedOut.into()),
            Ok(Came::Piece(_) | Came::End)
            | Err(AskError::Died | AskError::GivenUp | AskError::NotStarted(_)) => {
                Err(io::ErrorKind::BrokenPipe.into())
            }
        }
    }

    /// The next piece, or `None` after the last one. The time counts for this piece alone.
    ///
    /// # Errors
    ///
    /// Fails when none came. There will be no more then.
    pub fn next(&mut self, patience: Patience<'_>) -> Result<Option<Vec<u8>>, AskError> {
        if self.is_over {
            return Ok(None);
        }
        match self.take(patience)? {
            Came::Piece(piece) => Ok(Some(piece)),
            Came::End => {
                self.is_over = true;
                Ok(None)
            }
            Came::Started => Err(AskError::Died),
        }
    }

    fn take(&mut self, patience: Patience<'_>) -> Result<Came, AskError> {
        wait(patience, |time| match self.pieces.recv_timeout(time) {
            Ok(came) => Ok(Some(came)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(AskError::Died),
        })
    }
}

/// Hands on what the helper writes. The helper may have been taken over, so no length is
/// believed that is larger than a piece can be.
fn receive(mut output: impl Read, app: &SyncSender<Came>) -> io::Result<()> {
    let gone = |_| io::Error::from(io::ErrorKind::BrokenPipe);
    skip_to_mark(&mut output)?;
    app.send(Came::Started).map_err(gone)?;
    loop {
        let mut length = [0; 4];
        output.read_exact(&mut length)?;
        let length = u32::from_le_bytes(length);
        if length == END {
            return app.send(Came::End).map_err(gone);
        }
        let length = usize::try_from(length).unwrap_or(usize::MAX);
        if length > LARGEST_PIECE {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut piece = vec![0; length];
        output.read_exact(&mut piece)?;
        app.send(Came::Piece(piece)).map_err(gone)?;
    }
}

fn skip_to_mark(output: &mut impl Read) -> io::Result<()> {
    let mut before = Vec::new();
    while !before.ends_with(MARK) {
        if before.len() > LONGEST {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut byte = [0];
        output.read_exact(&mut byte)?;
        before.push(byte[0]);
    }
    Ok(())
}

/// The helper's way to the app.
#[derive(Debug)]
pub struct Outlet(BufWriter<File>);

impl Outlet {
    /// Sends one piece, which is given in parts. It may wait here until [`Self::flush`] or
    /// until more has come together.
    ///
    /// # Errors
    ///
    /// Fails when the app is gone, or when the piece is larger than [`LARGEST_PIECE`].
    pub fn send(&mut self, parts: &[&[u8]]) -> io::Result<()> {
        let length = parts.iter().map(|part| part.len()).sum::<usize>();
        if length > LARGEST_PIECE {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let length = u32::try_from(length).map_err(io::Error::other)?;
        self.0.write_all(&length.to_le_bytes())?;
        parts.iter().try_for_each(|part| self.0.write_all(part))
    }

    /// Lets the app have what waits here.
    ///
    /// # Errors
    ///
    /// Fails when the app is gone.
    pub fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// The helper's side of a [`Stream`]: locks itself in and answers once. The file is given at
/// its beginning. If `answer` fails, the app learns only that the helper broke down.
///
/// It has to be called at the very start of the program, before there are other threads.
pub fn serve_stream(
    limits: &Limits,
    answer: impl FnOnce(File, &[u8], &mut Outlet) -> io::Result<()>,
) {
    // Fails when the app is gone, or when somebody started this by hand.
    let _ = try_serve(limits, answer);
}

fn try_serve(
    limits: &Limits,
    answer: impl FnOnce(File, &[u8], &mut Outlet) -> io::Result<()>,
) -> io::Result<()> {
    let (mut file, output, mut asked) = ends()?;
    let mut request = Vec::new();
    asked.read_to_end(&mut request)?;
    // Better no answer than one without the lock.
    #[cfg(target_os = "linux")]
    super::lock::lock(limits)?;
    #[cfg(not(target_os = "linux"))]
    let _ = limits;
    #[cfg(target_os = "linux")]
    // Only makes it faster.
    let _ = rustix::pipe::fcntl_setpipe_size(&output, LARGEST_PIECE);

    let mut outlet = Outlet(BufWriter::with_capacity(BUFFER, output));
    outlet.0.write_all(MARK)?;
    outlet.flush()?;
    file.rewind()?;
    answer(file, &request, &mut outlet)?;
    outlet.0.write_all(&END.to_le_bytes())?;
    outlet.flush()
}

/// The file, the way to the app, and the request.
#[cfg(unix)]
fn ends() -> io::Result<(File, File, File)> {
    use std::os::fd::AsFd as _;
    Ok((
        io::stdin().as_fd().try_clone_to_owned()?.into(),
        io::stdout().as_fd().try_clone_to_owned()?.into(),
        io::stderr().as_fd().try_clone_to_owned()?.into(),
    ))
}

#[cfg(windows)]
fn ends() -> io::Result<(File, File, File)> {
    use std::os::windows::io::AsHandle as _;
    Ok((
        io::stdin().as_handle().try_clone_to_owned()?.into(),
        io::stdout().as_handle().try_clone_to_owned()?.into(),
        io::stderr().as_handle().try_clone_to_owned()?.into(),
    ))
}

#[cfg(test)]
mod tests;
