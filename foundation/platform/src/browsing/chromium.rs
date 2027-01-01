//! Any browser that is built on Chromium, without a window of its own.
//!
//! It is started with a folder of its own, never with that of the user, and listens to
//! nobody but the pipe to us. The language on that pipe is the `DevTools` protocol, messages
//! in JSON with a 0 after each. Only what is in its stable part is used, together with its
//! stream of pictures, which has existed for ten years.

use std::io::{self, BufRead as _, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use self::pilot::Pilot;
use super::{Engine, Hearing, Order, Start, StartError, TabId};

mod events;
mod keys;
mod local;
mod orders;
mod paint;
mod pilot;
mod tab;
mod telling;

/// Whether this system can run one for us.
pub const CAN_RUN: bool = cfg!(target_os = "linux");

/// The pipe is at the places 3 and 4, and no safe function of Rust can put it there. The
/// shell can, and is gone afterwards.
const AT_ITS_PLACES: &str = r#"exec "$0" "$@" 3<&0 4>&1 </dev/null >/dev/null"#;

/// How long it may take to write down what it has to.
const FAREWELL: Duration = Duration::from_secs(3);

/// What the one thread that decides has to hear.
enum Heard {
    Order(TabId, Order),
    Message(Value),
    /// Nobody gives orders any more, or the browser has ended.
    End,
}

/// Starts a browser. Blocks for a moment.
///
/// # Errors
///
/// Fails if the program cannot be started.
pub fn start(program: &Path, start: &Start) -> Result<(Engine, Hearing), StartError> {
    if !CAN_RUN {
        return Err(StartError::Missing);
    }
    let folder = |name: &str, path: &Path| {
        let mut argument = std::ffi::OsString::from(name);
        argument.push(path);
        argument
    };
    // What it complains about is for those who look for a fault.
    let complaints = if log::log_enabled!(log::Level::Debug) {
        Stdio::inherit()
    } else {
        Stdio::null()
    };
    let mut child = Command::new("/bin/sh")
        .args(["-c", AT_ITS_PLACES])
        .arg(program)
        .args(["--headless=new", "--remote-debugging-pipe"])
        .arg(folder("--user-data-dir=", start.data.as_path()))
        .arg(folder("--disk-cache-dir=", start.cache.as_path()))
        // It is no browser of its own here, and the user has set nothing up in it.
        .args(["--no-first-run", "--no-default-browser-check", "--disable-sync"])
        .args(["--disable-extensions", "--disable-component-update"])
        // Onyx lets the wheel run out already.
        .args(["--disable-smooth-scrolling", "--hide-scrollbars=false"])
        // Would ask for the password of the keyring, with nobody knowing why.
        .arg("--password-store=basic")
        .arg("--no-startup-window")
        // Without a window it finds no mouse, and pages would look as on a phone.
        .arg("--blink-settings=primaryHoverType=2,availableHoverTypes=2,primaryPointerType=4,availablePointerTypes=4")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(complaints)
        .spawn()?;
    let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(io::Error::from(io::ErrorKind::BrokenPipe).into());
    };

    let (engine, orders) = Engine::new();
    let (news, hearing) = async_channel::unbounded();
    let (tell, heard) = mpsc::channel();
    let pictures = paint::painter(news.clone())?;

    let passes = tell.clone();
    thread::Builder::new()
        .name("browser orders".into())
        .spawn(move || {
            for (tab, order) in orders {
                // Fails only if the browser has ended.
                let _ = passes.send(Heard::Order(tab, order));
            }
            let _ = passes.send(Heard::End);
        })?;
    thread::Builder::new()
        .name("browser news".into())
        .spawn(move || {
            for message in BufReader::new(output).split(0).map_while(Result::ok) {
                let Ok(message) = serde_json::from_slice(&message) else {
                    continue;
                };
                if tell.send(Heard::Message(message)).is_err() {
                    return;
                }
            }
            let _ = tell.send(Heard::End);
        })?;
    let mut pilot = Pilot::new(input, news, pictures, start.downloads.clone());
    thread::Builder::new()
        .name("browser pilot".into())
        .spawn(move || {
            pilot.begin();
            while let Ok(heard) = heard.recv() {
                match heard {
                    Heard::Order(tab, order) => pilot.obey(tab, order),
                    Heard::Message(message) => pilot.hear(&message),
                    Heard::End => break,
                }
            }
            pilot.end();
            drop(pilot);
            leave(child);
        })?;
    Ok((engine, hearing))
}

/// Lets it write down what it keeps, and then makes sure that it is gone.
fn leave(mut child: Child) {
    let begun = Instant::now();
    while begun.elapsed() < FAREWELL {
        if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
    // Both fail only if it has ended.
    let _ = child.kill();
    let _ = child.wait();
}

/// Writes one message.
fn write(pipe: &mut impl io::Write, message: &Value) {
    let mut text = message.to_string();
    text.push('\0');
    // Fails only if the browser has ended, which the other thread notices.
    let _ = pipe.write_all(text.as_bytes());
}
