//! One helper for each file, which it gets as its standard input. This works on every
//! system. The answer comes through the standard output.
//!
//! So far only the time is limited here. Windows and macOS have ways of their own to lock
//! a process in, which come with their support (M10).

use std::fs::File;
use std::io::{self, Read as _, Seek as _, Write as _};
use std::process::{Child, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;

use super::{AskError, LONGEST, Limits, Patience, Program, Reply, wait};

/// The request, as two letters for each byte.
const REQUEST: &str = "ONYX_HELPER_REQUEST";

/// Stands before the answer. A library may have written something of its own before.
const MARK: &[u8] = b"\x01onyx helper answers\x02";

#[derive(Debug)]
pub(super) struct Confined {
    program: Program,
    answer: u64,
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        // Fails only when it has ended already.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Confined {
    pub(super) fn new(program: Program, answer: u64) -> Self {
        Self { program, answer }
    }

    #[expect(clippy::unused_self, reason = "on Linux there is something to end")]
    pub(super) fn rest(&mut self) {}

    pub(super) fn ask(
        &mut self,
        file: &File,
        request: &[u8],
        patience: Patience<'_>,
    ) -> Result<Reply, AskError> {
        let mut command = self.program.command();
        command.env(REQUEST, to_letters(request));
        command.stdin(file.try_clone().map_err(AskError::NotStarted)?);
        let child = command.stdout(Stdio::piped()).spawn();
        let mut running = Running(child.map_err(AskError::NotStarted)?);
        let output = running.0.stdout.take().ok_or(AskError::Died)?;

        // A little more than the answer, for what others write before it.
        let most = self.answer.saturating_add(2 * LONGEST as u64);
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let mut all = Vec::new();
            let read = output.take(most).read_to_end(&mut all);
            // Fails when nobody waits any more. The end of the helper ends this too.
            let _ = sender.send(read.map(|_| all));
        });
        let all = wait(patience, |time| match receiver.recv_timeout(time) {
            Ok(Ok(all)) => Ok(Some(all)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => Err(AskError::Died),
        })?;
        parse(&all, self.answer).ok_or(AskError::Died)
    }
}

pub(super) fn serve(_: &Limits, mut answer: impl FnMut(File, &[u8]) -> Reply) {
    let request = std::env::var(REQUEST).ok().and_then(|it| from_letters(&it));
    // Without a request somebody started this by hand.
    let (Some(request), Ok(mut file)) = (request, input()) else {
        return;
    };
    if file.rewind().is_ok() {
        let reply = answer(file, &request);
        // Fails when the app is gone, and then nobody misses it.
        let _ = write(&reply);
    }
}

#[cfg(unix)]
fn input() -> io::Result<File> {
    use std::os::fd::AsFd as _;
    Ok(File::from(io::stdin().as_fd().try_clone_to_owned()?))
}

#[cfg(windows)]
fn input() -> io::Result<File> {
    use std::os::windows::io::AsHandle as _;
    Ok(File::from(io::stdin().as_handle().try_clone_to_owned()?))
}

fn write(reply: &Reply) -> io::Result<()> {
    let mut output = io::stdout().lock();
    output.write_all(MARK)?;
    output.write_all(&(reply.head.len() as u64).to_le_bytes())?;
    output.write_all(&(reply.body.len() as u64).to_le_bytes())?;
    output.write_all(&reply.head)?;
    output.write_all(&reply.body)?;
    output.flush()
}

fn parse(all: &[u8], most: u64) -> Option<Reply> {
    let start = all.windows(MARK.len()).position(|part| part == MARK)?;
    let rest = &all[start + MARK.len()..];
    let (head, rest) = rest.split_first_chunk()?;
    let (body, rest) = rest.split_first_chunk()?;
    let body = u64::from_le_bytes(*body);
    if body > most {
        return None;
    }
    let (head, rest) = rest.split_at_checked(u64::from_le_bytes(*head).try_into().ok()?)?;
    let (body, _) = rest.split_at_checked(body.try_into().ok()?)?;
    Some(Reply {
        head: head.to_vec(),
        body: body.to_vec(),
    })
}

fn to_letters(bytes: &[u8]) -> String {
    let digit = |it| char::from_digit(u32::from(it), 16).unwrap_or_default();
    let pairs = bytes.iter().map(|it| [digit(it >> 4), digit(it & 15)]);
    pairs.flatten().collect()
}

fn from_letters(text: &str) -> Option<Vec<u8>> {
    let pairs = text.as_bytes().chunks(2);
    let pairs = pairs.map(|pair| u8::from_str_radix(str::from_utf8(pair).ok()?, 16).ok());
    pairs.collect()
}
