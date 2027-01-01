//! The process that holds WebKit. All of its work is on one thread, as the library wants it.
//!
//! The parts share a [`Desk`]. WebKit calls back while it is being called, so nothing here
//! holds a borrow of it while it calls the library: whoever needs a tab takes an `Rc` first.

#![allow(
    unsafe_code,
    reason = "a library in C, and each call says why it is sound"
)]

use std::ffi::c_void;
use std::io::{self, BufRead as _, Write as _};
use std::path::PathBuf;
use std::ptr;
use std::thread;

use rustix::stdio::{dup2_stdin, dup2_stdout};

use self::desk::Desk;
use self::ffi as c;
use super::{Line, Said};

mod classes;
mod deciding;
mod desk;
mod ffi;
mod input;
mod pace;
mod pages;
mod saving;
mod signals;
mod tabs;
mod wants;

/// What it was started with.
struct Given {
    shared: PathBuf,
    data: PathBuf,
    cache: PathBuf,
    downloads: PathBuf,
}

/// Draws pages for the app until that is gone. Has to be called before there are other
/// threads.
pub fn serve() {
    let mut given = std::env::args_os().skip(2).map(PathBuf::from);
    let (Some(shared), Some(data), Some(cache), Some(downloads)) =
        (given.next(), given.next(), given.next(), given.next())
    else {
        return;
    };
    let given = Given {
        shared,
        data,
        cache,
        downloads,
    };
    if let Err(error) = run(given) {
        eprintln!("the browser engine ends: {error}");
    }
}

fn run(given: Given) -> io::Result<()> {
    // The processes of the pages inherit these. They must not write between our lines, and
    // not hold the pipe open once we are gone.
    let lines = rustix::io::fcntl_dupfd_cloexec(io::stdin(), 3)?;
    let out = rustix::io::fcntl_dupfd_cloexec(io::stdout(), 3)?;
    let nothing = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/null")?;
    dup2_stdin(&nothing)?;
    dup2_stdout(&nothing)?;

    c::load(super::LIBRARY)?;
    Desk::open(given, out.into())?;
    // SAFETY: the library is loaded, and no pointer is passed on.
    let main = unsafe { c::g_main_loop_new(ptr::null_mut(), 0) };
    let target = main as usize;
    thread::Builder::new()
        .name("orders".into())
        .spawn(move || {
            for line in io::BufReader::new(std::fs::File::from(lines)).lines() {
                let Ok(line) = line else { break };
                if let Ok(line) = serde_json::from_str::<Line>(&line) {
                    let line = Box::into_raw(Box::new(line));
                    // SAFETY: this may be called from any thread. `obey` runs once and owns the box.
                    unsafe { c::g_idle_add_full(0, obey, line.cast(), None) };
                }
            }
            // The app is gone.
            // SAFETY: may be called from any thread, and the loop is never freed.
            unsafe { c::g_main_loop_quit(target as *mut c_void) };
        })?;
    // SAFETY: `main` was made above.
    unsafe { c::g_main_loop_run(main) };
    Desk::close();
    Ok(())
}

/// Does what one line says, on the thread of the library.
unsafe extern "C" fn obey(line: *mut c_void) -> c::Bool {
    // SAFETY: made by `Box::into_raw` above, and this runs once for each.
    match *unsafe { Box::from_raw(line.cast::<Line>()) } {
        Line::Order(tab, order) => tabs::obey(tab, order),
        Line::Free(slot) => pace::free(slot),
    }
    // Not again.
    0
}

/// Writes a line for the app. If that is gone, so are we soon.
fn say(said: &Said) {
    Desk::with(|desk| {
        if let Ok(mut line) = serde_json::to_string(said) {
            line.push('\n');
            let _ = desk.out.borrow_mut().write_all(line.as_bytes());
        }
    });
}

fn tell(tab: super::TabId, news: super::News) {
    say(&Said::News(tab, news));
}
