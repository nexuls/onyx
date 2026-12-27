//! [`Ffmpeg`]: the installed `ffmpeg` and `ffprobe`, which know nearly every film and song
//! ([0015](../../../.agents/decisions/0015-ffmpeg.md)).
//!
//! They get the opened file as their input, and never its name. They may open nothing else,
//! so a playlist inside of a film leads nowhere. On Linux `bwrap` locks them in as well, if
//! that is installed. What the arguments mean is known only to those who give them.

use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use crate::lock_in::{SEEN, can_lock_in, in_path, world};

/// How the opened file is named in the arguments, after `-i`.
pub const FILM: &str = "fd:";

/// Only the opened file. Stands before `-i`.
const ONLY_THIS: [&str; 4] = ["-protocol_whitelist", "fd", "-fd", "0"];

/// Describing a film takes a fraction of a second, unless the disk sleeps.
const PATIENCE: Duration = Duration::from_secs(20);

/// Films with thousands of chapters have less.
const LONGEST: u64 = 16 << 20;

/// The installed programs.
#[derive(Clone, Debug)]
pub struct Ffmpeg {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
}

/// An `ffmpeg` that is decoding. Dropping it ends it.
#[derive(Debug)]
pub struct Decoding(Child);

impl Ffmpeg {
    /// Looks for both. Blocks for a moment.
    #[must_use]
    pub fn installed() -> Option<Self> {
        let find = |name: &str| {
            let name = if cfg!(target_os = "windows") {
                format!("{name}.exe")
            } else {
                name.to_owned()
            };
            in_path(&name).into_iter().find(|place| place.is_file())
        };
        Some(Self {
            ffmpeg: find("ffmpeg")?,
            ffprobe: find("ffprobe")?,
        })
    }

    /// What `ffprobe` writes about a film. The arguments say what is wanted, and how.
    ///
    /// # Errors
    ///
    /// Fails when the program does not start, takes too long, or cannot read the film.
    pub fn describe(&self, film: File, arguments: &[&str]) -> io::Result<Vec<u8>> {
        let mut command = locked_in(&self.ffprobe);
        command.args(["-v", "quiet"]).args(ONLY_THIS);
        command.args(["-i", FILM]).args(arguments);
        command.stdin(film).stdout(Stdio::piped());
        let mut child = quiet(&mut command).spawn()?;
        let output = child.stdout.take();
        let decoding = Decoding(child);
        // Ends the reading below too, since the pipe closes with the program.
        let reading = std::thread::spawn(move || {
            let mut written = Vec::new();
            let output = output.map(|it| it.take(LONGEST).read_to_end(&mut written));
            output.transpose().map(|_| written)
        });
        let start = Instant::now();
        while !reading.is_finished() {
            if start.elapsed() > PATIENCE {
                drop(decoding);
                return Err(io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        reading
            .join()
            .unwrap_or_else(|_| Err(io::ErrorKind::Other.into()))
    }

    /// Lists what the program can do, for example with `-decoders`. It gets no file.
    ///
    /// # Errors
    ///
    /// Fails when the program does not start.
    pub fn list(&self, argument: &str) -> io::Result<Vec<u8>> {
        let mut command = locked_in(&self.ffmpeg);
        command.args(["-v", "quiet", argument]);
        command.stdin(Stdio::null()).stdout(Stdio::piped());
        Ok(quiet(&mut command).output()?.stdout)
    }

    /// Begins to decode a film. `before` stands in front of the film, `after` behind it, and
    /// what they send to `pipe:1` can be read.
    ///
    /// # Errors
    ///
    /// Fails when the program does not start.
    pub fn decode(
        &self,
        film: File,
        before: &[String],
        after: &[String],
    ) -> io::Result<(Decoding, ChildStdout)> {
        let mut command = locked_in(&self.ffmpeg);
        command.args(["-v", "quiet", "-nostdin"]).args(ONLY_THIS);
        command.args(before).args(["-i", FILM]).args(after);
        command.stdin(film).stdout(Stdio::piped());
        let mut child = quiet(&mut command).spawn()?;
        let output = child.stdout.take();
        let decoding = Decoding(child);
        Ok((decoding, output.ok_or(io::ErrorKind::BrokenPipe)?))
    }
}

impl Drop for Decoding {
    fn drop(&mut self) {
        // Fails when it has ended, which is fine.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The program in a world without files, or as it is where that is not possible.
fn locked_in(program: &Path) -> Command {
    let real = program.canonicalize();
    let real = real.unwrap_or_else(|_| program.to_path_buf());
    if !can_lock_in() || !SEEN.iter().any(|seen| real.starts_with(seen)) {
        return Command::new(program);
    }
    let mut command = world();
    command.arg("--").arg(real);
    command
}

fn quiet(command: &mut Command) -> &mut Command {
    command.stderr(Stdio::null());
    apart(command)
}

/// Windows would open a console for each.
#[cfg(windows)]
fn apart(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW)
}

#[cfg(not(windows))]
const fn apart(command: &mut Command) -> &mut Command {
    command
}

#[cfg(test)]
mod tests;
