//! Runs a program to its end, unless the job is cancelled before.
//!
//! What the program writes is read by two threads. If only one stream were read, the
//! program would wait for ever as soon as the other one is full. This thread waits
//! for both and looks at the brake of the job in between.
//!
//! Killing is safe here because these programs only read. A command that changes a
//! repository needs a chance to remove its lock files, and must not use this.

use std::io::{self, Read};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use onyx_jobs::{Control, State};

use crate::GitError;

/// How often a waiting job looks whether it was cancelled.
const GLANCE: Duration = Duration::from_millis(20);

/// Which stream was read to its end.
enum Stream {
    Output,
    Errors,
}

type Collected = (Stream, io::Result<Vec<u8>>);

/// Runs the program and returns what it wrote. It gets no input, so that it cannot
/// wait for any. Blocks.
pub(crate) fn run(command: &mut Command, control: &Control) -> Result<Vec<u8>, GitError> {
    if control.state() == State::Cancelled {
        return Err(GitError::Cancelled);
    }
    without_console(command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = Running(command.spawn().map_err(GitError::Start)?);
    let (done, ended) = mpsc::channel();
    collect(child.0.stdout.take(), Stream::Output, done.clone())?;
    collect(child.0.stderr.take(), Stream::Errors, done)?;

    let (mut output, mut errors) = (None, None);
    while output.is_none() || errors.is_none() {
        match ended.recv_timeout(GLANCE) {
            Ok((Stream::Output, bytes)) => output = Some(bytes.map_err(GitError::Answer)?),
            Ok((Stream::Errors, bytes)) => errors = Some(bytes.map_err(GitError::Answer)?),
            Err(RecvTimeoutError::Timeout) if control.state() == State::Cancelled => {
                return Err(GitError::Cancelled);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                return Err(GitError::Answer(io::ErrorKind::BrokenPipe.into()));
            }
        }
    }
    let status = child.0.wait().map_err(GitError::Answer)?;
    if status.success() {
        Ok(output.unwrap_or_default())
    } else {
        let words = errors.unwrap_or_default();
        let words = String::from_utf8_lossy(&words).trim().to_owned();
        Err(GitError::Failed { words })
    }
}

/// Reads a stream on a thread of its own. If the program is killed, the thread ends
/// as soon as nobody holds the other end.
fn collect(
    stream: Option<impl Read + Send + 'static>,
    name: Stream,
    done: Sender<Collected>,
) -> Result<(), GitError> {
    let read = move || {
        let mut bytes = Vec::new();
        let result = stream.map_or(Ok(0), |mut stream| stream.read_to_end(&mut bytes));
        // Fails when the job was cancelled in the meantime.
        let _ = done.send((name, result.map(|_| bytes)));
    };
    let thread = std::thread::Builder::new().name("git".into());
    thread.spawn(read).map_err(GitError::Answer)?;
    Ok(())
}

/// A program that never outlives the wait for it, however that ends.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        // Both do nothing when it has ended and somebody has waited for it.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Otherwise a black window would flash up for each command.
#[cfg(windows)]
fn without_console(command: &mut Command) {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
const fn without_console(_: &mut Command) {}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn both_streams_may_be_long() {
        let script = "head -c 1000000 /dev/zero >&2; head -c 1000000 /dev/zero";
        let output = run(&mut shell(script), &Control::default()).unwrap();
        assert_eq!(output.len(), 1_000_000);
    }

    #[test]
    fn a_failure_comes_with_its_words() {
        let result = run(
            &mut shell("echo out; echo ' why ' >&2; exit 3"),
            &Control::default(),
        );
        assert!(matches!(result, Err(GitError::Failed { words }) if words == "why"));
    }

    #[test]
    fn nothing_can_wait_for_input() {
        let output = run(&mut shell("cat; echo over"), &Control::default()).unwrap();
        assert_eq!(output, b"over\n");
    }

    #[test]
    fn a_program_that_is_missing_is_reported() {
        let result = run(&mut Command::new("/no/such/program"), &Control::default());
        assert!(matches!(result, Err(GitError::Start(_))));
    }

    #[test]
    fn cancelling_ends_a_program_that_never_would() {
        let tree = Tree::new(&[]);
        let started = tree.at("started");
        let control = Control::default();
        let cancels = std::thread::spawn({
            let (control, started) = (control.clone(), started.clone());
            move || {
                while !started.exists() {
                    std::thread::yield_now();
                }
                control.cancel();
            }
        });
        let mut command = shell("echo $$ > \"$0\"; exec sleep 600");
        let result = run(command.arg(&started), &control);
        cancels.join().unwrap();
        assert!(matches!(result, Err(GitError::Cancelled)));
        // Nobody would wait for it any more.
        let process = std::fs::read_to_string(started).unwrap();
        let mut alive = Command::new("kill");
        alive.args(["-0", process.trim()]).stderr(Stdio::null());
        assert!(!alive.status().unwrap().success());
    }

    #[test]
    fn a_cancelled_job_starts_nothing() {
        let control = Control::default();
        control.cancel();
        let result = run(&mut Command::new("/no/such/program"), &control);
        assert!(matches!(result, Err(GitError::Cancelled)));
    }
}
