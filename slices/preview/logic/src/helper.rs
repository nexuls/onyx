//! The helper: what it may use, and what it does with a request.
//!
//! It runs in the program of the app, which has to ask [`is_helper`] first of all.

use std::fs::File;
use std::io;

use onyx_platform::confined::{self, Confined, Limits, Program, Reply};

use crate::picture::Unreadable;
use crate::{decode, wire};

/// Makes the app a helper. Nobody has to type it, so it says what it is for.
const ARGUMENT: &str = "--read-files-for-onyx";

/// Room for a picture before and after it is made smaller. Counts the program too, which
/// takes a few hundred megabytes of addresses, though hardly any memory.
const MEMORY: u64 = 3 << 29;

/// Whether this process was started to read files, and not to show a window.
#[must_use]
pub fn is_helper() -> bool {
    std::env::args_os().nth(1).is_some_and(|it| it == ARGUMENT)
}

/// Answers the app until it is gone. Has to be called before there are other threads.
pub fn serve() {
    let readable = confined::font_folders();
    let limits = Limits {
        memory: MEMORY,
        answer: wire::MOST,
        readable,
    };
    confined::serve(&limits, answer);
}

/// The running program as a helper.
pub(crate) fn program() -> io::Result<Program> {
    Program::this(&[ARGUMENT])
}

pub(crate) fn start(program: Program) -> Confined {
    Confined::new(program, wire::MOST)
}

fn answer(file: File, request: &[u8]) -> Reply {
    let side = wire::parse_request(request).ok_or(Unreadable::Unknown);
    wire::reply(side.and_then(|side| decode::decode(file, side)))
}
