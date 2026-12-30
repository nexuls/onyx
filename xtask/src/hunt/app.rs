//! [`App`]: the running app, which is told what to do and answers.
//!
//! The commands are those of the driver of GPUI Kit, one in a line, and each has one
//! line of JSON as its answer. Everything said is kept, to repeat what led to a fault.

use std::io::{BufRead, BufReader, Read, Write as _};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use serde_json::Value;

use super::home::Home;
use super::menus;

/// A window that is busy for longer than this is frozen, also on a slow computer.
const PATIENCE: Duration = Duration::from_secs(30);

/// How the app was lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lost {
    /// It ended before it was asked to.
    Ended,
    /// It runs, but does not answer.
    Silent,
}

/// All that is left of the app once it is over.
pub(super) struct Ending {
    pub(super) lost: Option<Lost>,
    /// `None` if it had to be killed.
    pub(super) status: Option<ExitStatus>,
    pub(super) log: Vec<String>,
    pub(super) commands: Vec<String>,
}

pub(super) struct App {
    child: Child,
    input: ChildStdin,
    answers: Receiver<String>,
    log: Arc<Mutex<Vec<String>>>,
    commands: Vec<String>,
}

impl App {
    /// Opens the app in the folder with the files of this home.
    pub(super) fn start(program: &Path, home: &Home) -> Result<Self> {
        let mut command = Command::new(program);
        home.surround(&mut command);
        let mut child = command
            .arg(home.files())
            .env("GPUI_KIT_DRIVER", "stdin")
            .env("GPUI_KIT_DRIVER_SIZE", "1200x800")
            .env("ONYX_LOG", "warn")
            .env("RUST_BACKTRACE", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("could not start {}", program.display()))?;
        let input = child.stdin.take().context("no way to write to the app")?;
        let output = child.stdout.take().context("no way to hear the app")?;
        let errors = child.stderr.take().context("no way to read the log")?;

        let (sender, answers) = channel();
        // Both end with the app, when the pipes close.
        thread::spawn(move || each_line(output, |line| drop(sender.send(line))));
        let log = Arc::new(Mutex::new(Vec::new()));
        let lines = log.clone();
        thread::spawn(move || {
            each_line(errors, |line| {
                lines
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(line);
            });
        });
        Ok(Self {
            child,
            input,
            answers,
            log,
            commands: Vec::new(),
        })
    }

    /// Its process.
    pub(super) fn id(&self) -> u32 {
        self.child.id()
    }

    /// Gives one command and waits for its answer.
    pub(super) fn ask(&mut self, command: &str) -> Result<Value, Lost> {
        self.commands.push(command.to_owned());
        if writeln!(self.input, "{command}").is_err() {
            return Err(Lost::Ended);
        }
        let asked = Instant::now();
        let until = asked + PATIENCE;
        let mut has_looked = false;
        loop {
            // Whatever a child of the app writes there is no answer.
            let left = until.saturating_duration_since(Instant::now());
            let Ok(line) = self.answers.recv_timeout(left.min(Duration::from_secs(1))) else {
                if ended(&mut self.child, Duration::ZERO).is_some() {
                    return Err(Lost::Ended);
                }
                if left.is_zero() {
                    return Err(Lost::Silent);
                }
                if !has_looked && asked.elapsed() > menus::LOOK_AFTER {
                    menus::close(self.child.id());
                    has_looked = true;
                }
                continue;
            };
            if let Some(answer) = as_answer(&line) {
                return Ok(answer);
            }
        }
    }

    /// Saves how the window looks, if anybody can. The app may be frozen, and on Linux
    /// its own pictures do not work, so there the whole virtual screen is taken.
    pub(super) fn take_picture(&mut self, file: &Path) {
        if ended(&mut self.child, Duration::ZERO).is_some() {
            return;
        }
        if cfg!(target_os = "linux") {
            let taken = Command::new("import")
                .args(["-window", "root"])
                .arg(file)
                .stderr(Stdio::null())
                .status();
            if !taken.is_ok_and(|status| status.success()) {
                println!("  no picture: ImageMagick could not take one");
            }
        } else {
            let command = format!("screenshot '{}'", file.display());
            if writeln!(self.input, "{command}").is_ok() {
                drop(self.answers.recv_timeout(Duration::from_secs(10)));
            }
        }
    }

    /// Asks the app to quit unless it is lost, and collects what is left.
    pub(super) fn finish(mut self, mut lost: Option<Lost>) -> Ending {
        if lost.is_none() {
            drop(writeln!(self.input, "quit"));
        }
        let patience = match lost {
            Some(Lost::Silent) => Duration::ZERO,
            Some(Lost::Ended) | None => PATIENCE,
        };
        let status = ended(&mut self.child, patience);
        if status.is_none() {
            lost = Some(Lost::Silent);
            drop(self.child.kill());
            drop(self.child.wait());
        }
        // The last words may still be on their way.
        thread::sleep(Duration::from_millis(100));
        let log = self.log.lock().unwrap_or_else(PoisonError::into_inner);
        Ending {
            lost,
            status,
            log: log.clone(),
            commands: self.commands,
        }
    }
}

/// Waits for the end of a program, but not for ever.
fn ended(child: &mut Child, patience: Duration) -> Option<ExitStatus> {
    let until = Instant::now() + patience;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        if Instant::now() >= until {
            return None;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn as_answer(line: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(line).ok()?;
    value.get("ok")?.is_boolean().then_some(value)
}

/// Hands over each line, also those that are not text.
fn each_line(source: impl Read, mut take: impl FnMut(String)) {
    let mut source = BufReader::new(source);
    let mut line = Vec::new();
    while source
        .read_until(b'\n', &mut line)
        .is_ok_and(|read| read > 0)
    {
        take(String::from_utf8_lossy(&line).trim_end().to_owned());
        line.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_answers_count() {
        assert!(as_answer(r#"{"ok":true,"x":1}"#).is_some());
        assert!(as_answer(r#"{"ok":false,"error":"no"}"#).is_some());
        for line in ["", "hello", "1", r#"{"x":1}"#] {
            assert!(as_answer(line).is_none(), "{line}");
        }
    }
}
