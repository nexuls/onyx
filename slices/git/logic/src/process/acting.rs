//! Runs a program that changes a repository.
//!
//! It is never killed, since that would leave locks behind on which every later git
//! fails. On Unix it can be asked to stop, and tidies up. Elsewhere it goes on to its
//! end.

use std::io::{self, Read, Write as _};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use onyx_jobs::{Control, State};

use super::{GLANCE, read_on_thread, without_console};
use crate::GitError;

/// A hook can leave something running that holds on to our end of the line. After the
/// program itself has ended, its last words arrive at once.
const LAST_WORDS: Duration = Duration::from_millis(500);
/// Hooks can say very much. The end is what matters.
const MOST: usize = 16 * 1024;

/// Runs a program with this input. `says` gets the latest line of what it writes, also of
/// one that is written over again and again, as progress is. Blocks.
///
/// The answer and a failure have the words of both streams, because hooks and `git commit`
/// use either of them.
pub(crate) fn act(
    command: &mut Command,
    input: Vec<u8>,
    mut says: impl FnMut(&str),
    control: &Control,
) -> Result<String, GitError> {
    if control.state() == State::Cancelled {
        return Err(GitError::Cancelled);
    }
    without_console(command);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(GitError::Start)?;
    let (sender, news) = channel();
    if let Some(mut stdin) = child.stdin.take() {
        read_on_thread(move || {
            // Fails if it ends without reading, and then says why.
            let _ = stdin.write_all(&input);
        })?;
    }
    if let Some(output) = child.stdout.take() {
        pass_on(output, sender.clone())?;
    }
    if let Some(errors) = child.stderr.take() {
        pass_on(errors, sender)?;
    }

    let mut words = Vec::new();
    let mut asked = false;
    let status = loop {
        listen(&news, &mut words, &mut says);
        if control.state() == State::Cancelled && !asked {
            asked = true;
            ask_to_stop(&child);
        }
        if let Some(status) = child.try_wait().map_err(GitError::Answer)? {
            break status;
        }
    };
    let end = Instant::now();
    while end.elapsed() < LAST_WORDS && listen(&news, &mut words, &mut says) {}
    if status.success() {
        return Ok(legible(&words));
    }
    if asked {
        return Err(GitError::Cancelled);
    }
    Err(GitError::Failed {
        words: legible(&words),
    })
}

/// Takes what has come. Returns whether more can come.
fn listen(news: &Receiver<Vec<u8>>, words: &mut Vec<u8>, says: &mut impl FnMut(&str)) -> bool {
    match news.recv_timeout(GLANCE) {
        Ok(chunk) => {
            words.extend_from_slice(&chunk);
            let too_many = words.len().saturating_sub(2 * MOST);
            if too_many > 0 {
                words.drain(..words.len() - MOST);
            }
            let text = String::from_utf8_lossy(&chunk);
            let mut lines = text.split(['\n', '\r']).map(str::trim);
            if let Some(line) = lines.rfind(|line| !line.is_empty()) {
                says(line);
            }
            true
        }
        Err(RecvTimeoutError::Timeout) => true,
        Err(RecvTimeoutError::Disconnected) => {
            // The program may still run without writing. Do not ask without a pause.
            std::thread::sleep(GLANCE);
            false
        }
    }
}

fn pass_on(mut from: impl Read + Send + 'static, to: Sender<Vec<u8>>) -> Result<(), GitError> {
    read_on_thread(move || {
        let mut chunk = vec![0; 8 * 1024];
        loop {
            match from.read(&mut chunk) {
                Ok(0) => return,
                Ok(read) => {
                    if to.send(chunk[..read].to_vec()).is_err() {
                        return;
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return,
            }
        }
    })
}

/// Stopping this program will reach everything that it has started, as Ctrl+C does in a
/// terminal. Git leaves its helpers alone when it stops, and one that waits for a server
/// would go on doing so.
///
/// Such a program cannot read from a terminal, but waits until it is stopped. So this is
/// only for what the user can stop.
#[cfg(unix)]
pub(crate) fn stop_together(command: &mut Command) {
    use std::os::unix::process::CommandExt as _;
    command.process_group(0);
}

#[cfg(not(unix))]
pub(crate) const fn stop_together(_: &mut Command) {}

#[cfg(unix)]
fn ask_to_stop(child: &Child) {
    use rustix::process::{Pid, Signal, getpgid, kill_process, kill_process_group};
    // It is still ours, because nobody has waited for it yet.
    let program = Pid::from_child(child);
    let asked = if getpgid(Some(program)) == Ok(program) {
        // One that waits for a terminal hears nothing until it goes on.
        kill_process_group(program, Signal::TERM)
            .and_then(|()| kill_process_group(program, Signal::CONT))
    } else {
        kill_process(program, Signal::TERM)
    };
    if let Err(error) = asked {
        log::warn!("git could not be asked to stop: {error}");
    }
}

#[cfg(not(unix))]
const fn ask_to_stop(_: &Child) {}

/// The words as a terminal would show them at the end: without the lines that were
/// written over, and without colours.
fn legible(words: &[u8]) -> String {
    let text = String::from_utf8_lossy(words);
    let mut lines = Vec::new();
    for line in text.lines() {
        let last = line.trim_end_matches('\r').rsplit('\r').next();
        let mut plain = String::new();
        let mut characters = last.unwrap_or_default().chars();
        while let Some(character) = characters.next() {
            if character == '\u{1b}' {
                // `ESC [ 3 1 m` and the like, up to the first letter.
                characters.by_ref().find(char::is_ascii_alphabetic);
            } else if !character.is_control() || character == '\t' {
                plain.push(character);
            }
        }
        lines.push(plain.trim_end().to_owned());
    }
    lines.join("\n").trim().to_owned()
}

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
    fn it_reads_its_input_and_says_what_it_does() {
        let mut said = Vec::new();
        let script = "cat >/dev/null; printf 'a 1%%\\ra 2%%\\r'; sleep 0.1; echo end >&2";
        let input = vec![b'x'; 1_000_000];
        let note = |line: &str| said.push(line.to_owned());
        let answer = act(&mut shell(script), input, note, &Control::default());
        assert_eq!(said, ["a 2%", "end"]);
        // A line that was written over is gone from a terminal as well.
        assert!(answer.unwrap().ends_with("end"));
    }

    #[test]
    fn a_failure_has_the_words_of_both_streams() {
        let script = "printf 'x 1%%\\rx 2%%\\n'; printf '\\033[31mred\\033[0m\\n' >&2; exit 1";
        let result = act(&mut shell(script), Vec::new(), |_| {}, &Control::default());
        let Err(GitError::Failed { words }) = result else {
            panic!("{result:?}");
        };
        let mut lines: Vec<_> = words.lines().collect();
        lines.sort_unstable();
        assert_eq!(lines, ["red", "x 2%"]);
    }

    #[test]
    fn something_left_behind_does_not_hold_us_up() {
        let start = Instant::now();
        let result = act(
            &mut shell("sleep 20 &"),
            Vec::new(),
            |_| {},
            &Control::default(),
        );
        result.unwrap();
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn stopping_lets_it_tidy_up() {
        let tree = Tree::new(&[]);
        let (started, tidy) = (tree.at("started"), tree.at("tidy"));
        let control = Control::default();
        let stops = std::thread::spawn({
            let (control, started) = (control.clone(), started.clone());
            move || {
                while !started.exists() {
                    std::thread::yield_now();
                }
                control.cancel();
            }
        });
        let script =
            "trap 'echo > \"$1\"; exit 1' TERM; echo > \"$0\"; while :; do sleep 0.01; done";
        let mut command = shell(script);
        let result = act(
            command.args([started, tidy.clone()]),
            Vec::new(),
            |_| {},
            &control,
        );
        stops.join().unwrap();
        assert!(matches!(result, Err(GitError::Cancelled)));
        assert!(tidy.exists());
    }

    #[test]
    fn what_it_has_started_is_stopped_with_it() {
        let tree = Tree::new(&[]);
        let started = tree.at("started");
        let control = Control::default();
        let stops = std::thread::spawn({
            let (control, started) = (control.clone(), started.clone());
            move || {
                while !started.exists() {
                    std::thread::yield_now();
                }
                control.cancel();
            }
        });
        let mut command = shell("sleep 600 & echo $! > \"$0\"; wait");
        stop_together(command.arg(&started));
        let result = act(&mut command, Vec::new(), |_| {}, &control);
        stops.join().unwrap();
        assert!(matches!(result, Err(GitError::Cancelled)));
        let helper = std::fs::read_to_string(started).unwrap();
        let is_alive = || {
            let mut asks = Command::new("kill");
            asks.args(["-0", helper.trim()]).stderr(Stdio::null());
            asks.status().unwrap().success()
        };
        let start = Instant::now();
        while is_alive() {
            assert!(start.elapsed() < Duration::from_secs(10), "it goes on");
            std::thread::sleep(GLANCE);
        }
    }
}
