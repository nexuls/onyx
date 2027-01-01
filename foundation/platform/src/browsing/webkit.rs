//! WebKit, as the package `wpewebkit` of Linux brings it.
//!
//! Onyx starts itself again as a helper that loads the library. So Onyx also starts without
//! it, and lives on if it breaks down. Orders go to the helper as lines of JSON, and news
//! come back so. Pictures are in memory that both share, in a few slots that are used in
//! turn: a tab that is slow to draw holds up only itself.

use std::fs::File;
use std::io::{self, BufRead as _, BufReader, Write as _};
use std::os::fd::AsRawFd as _;
use std::os::unix::fs::FileExt as _;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::thread;

use async_channel::Sender;
use rustix::fs::{MemfdFlags, memfd_create};
use serde::{Deserialize, Serialize};

use super::{Engine, Hearing, News, Order, Picture, Start, StartError, TabId};

mod card;
mod helper;

pub use helper::serve;

/// What Onyx is started with to be the helper.
const ARGUMENT: &str = "--browser-engine";

/// The library, with the number that changes when programs have to.
const LIBRARY: &str = "libWPEWebKit-2.0.so.1";

/// How many pictures can be on their way.
const SLOTS: usize = 4;
/// The room for one, which is more than a screen with 5K has. Only what is used takes memory.
const SLOT: usize = 5120 * 2880 * 4;

/// To the helper.
#[derive(Debug, Serialize, Deserialize)]
enum Line {
    Order(TabId, Order),
    /// The picture in this slot was taken.
    Free(usize),
}

/// From the helper.
#[derive(Debug, Serialize, Deserialize)]
enum Said {
    News(TabId, News),
    Drawn {
        tab: TabId,
        slot: usize,
        width: u32,
        height: u32,
    },
}

/// Whether the library is there. Blocks.
#[must_use]
pub fn is_installed() -> bool {
    // Asking the loader would bring all of it into this process.
    let folders = ["/usr/lib", "/usr/lib64", "/usr/local/lib", "/lib"];
    let machine = format!("/usr/lib/{}-linux-gnu", std::env::consts::ARCH);
    let mut folders = folders.iter().copied().chain([machine.as_str()]);
    folders.any(|folder| std::path::Path::new(folder).join(LIBRARY).exists())
}

/// Whether this process was started to be the helper.
#[must_use]
pub fn is_helper() -> bool {
    std::env::args_os().nth(1).is_some_and(|it| it == ARGUMENT)
}

/// Starts the helper. Blocks for a moment.
///
/// # Errors
///
/// Fails if the library is missing or the helper cannot be started.
pub fn start(start: &Start) -> Result<(Engine, Hearing), StartError> {
    if !is_installed() {
        return Err(StartError::Missing);
    }
    let shared = memfd_create("onyx-pages", MemfdFlags::CLOEXEC).map_err(io::Error::from)?;
    let shared = File::from(shared);
    shared.set_len((SLOTS * SLOT) as u64)?;
    // Still leads to the same program after an update has replaced the file.
    let mut command = Command::new("/proc/self/exe");
    let place = format!("/proc/{}/fd/{}", std::process::id(), shared.as_raw_fd());
    command
        .args([ARGUMENT, &place])
        .args([start.data.as_path(), start.cache.as_path()])
        .arg(start.downloads.as_path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    if !log::log_enabled!(log::Level::Debug) {
        command.stderr(Stdio::null());
    }
    let (name, value) = card::environment();
    let mut child = command.env(name, value).spawn()?;
    let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(io::Error::from(io::ErrorKind::BrokenPipe).into());
    };

    let (engine, orders) = Engine::new();
    let (news, hearing) = async_channel::unbounded();
    let (lines, to_write) = mpsc::channel();
    let taken = lines.clone();
    thread::Builder::new()
        .name("browser orders".into())
        .spawn(move || {
            for (tab, order) in orders {
                // Fails only if the helper has ended.
                let _ = lines.send(Some(Line::Order(tab, order)));
            }
            let _ = lines.send(None);
        })?;
    thread::Builder::new()
        .name("browser pipe".into())
        .spawn(move || write(input, &to_write, child))?;
    thread::Builder::new()
        .name("browser news".into())
        .spawn(move || listen(BufReader::new(output), &shared, &taken, &news))?;
    Ok((engine, hearing))
}

/// Passes lines on until nobody gives orders any more. Then the helper ends.
fn write(mut input: ChildStdin, lines: &mpsc::Receiver<Option<Line>>, mut child: Child) {
    while let Ok(Some(line)) = lines.recv() {
        let Ok(mut text) = serde_json::to_string(&line) else {
            continue;
        };
        text.push('\n');
        if input.write_all(text.as_bytes()).is_err() {
            break;
        }
    }
    // It writes down what it has to, and ends by itself once it cannot read.
    drop(input);
    thread::sleep(std::time::Duration::from_millis(500));
    // Both fail only if it has ended.
    let _ = child.kill();
    let _ = child.wait();
}

fn listen(
    output: BufReader<std::process::ChildStdout>,
    shared: &File,
    lines: &mpsc::Sender<Option<Line>>,
    news: &Sender<(TabId, News)>,
) {
    for line in output.lines().map_while(Result::ok) {
        let said = match serde_json::from_str(&line) {
            Ok(said) => said,
            Err(error) => {
                log::debug!("the browser engine said {line:?}: {error}");
                continue;
            }
        };
        let told = match said {
            Said::News(tab, it) => (tab, it),
            Said::Drawn {
                tab,
                slot,
                width,
                height,
            } => {
                let picture = take(shared, slot, width, height);
                let _ = lines.send(Some(Line::Free(slot)));
                let Some(picture) = picture else {
                    continue;
                };
                (tab, News::Drawn(picture))
            }
        };
        if news.send_blocking(told).is_err() {
            break;
        }
    }
    // Ends the other threads if the helper broke down.
    let _ = lines.send(None);
}

fn take(shared: &File, slot: usize, width: u32, height: u32) -> Option<Picture> {
    let length = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if slot >= SLOTS || length > SLOT {
        return None;
    }
    let mut pixels = vec![0; length];
    shared
        .read_exact_at(&mut pixels, (slot * SLOT) as u64)
        .ok()?;
    // The engine leaves the fourth byte at 0, which would be an invisible picture.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel[3] = u8::MAX;
    }
    Some(Picture {
        width,
        height,
        pixels,
    })
}
