//! The helper: what it may use, and what it does with a request.
//!
//! It runs in the program of the app, which has to ask [`is_helper`] first of all.

use std::fs::File;
use std::io;

use onyx_platform::confined::{self, Confined, Limits, Program, Reply};

use crate::pdf::{self, Desk};
use crate::picture::{Side, Unreadable};
use crate::wire::{self, Request};
use crate::{decode, office, prose, table};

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
    let mut desk = Desk::default();
    confined::serve(&limits, |file, request| answer(&mut desk, file, request));
}

/// The running program as a helper.
pub(crate) fn program() -> io::Result<Program> {
    Program::this(&[ARGUMENT])
}

pub(crate) fn start(program: Program) -> Confined {
    Confined::new(program, wire::MOST)
}

pub(crate) fn answer(desk: &mut Desk, file: File, request: &[u8]) -> Reply {
    let Some(request) = Request::parse(request) else {
        return wire::reply(Err(Unreadable::Unknown));
    };
    match request {
        Request::Picture(side) => wire::reply(decode::decode(file, Side::new(side))),
        Request::Contents(key) => wire::reply_written(desk.open(file, key).map(pdf::contents)),
        Request::Table => wire::reply_written(table::read_book(file)),
        Request::Prose => wire::reply_written(prose::read(file)),
        Request::Inside(name, side) => wire::reply(prose::picture(file, &name, Side::new(side))),
        Request::Notes => wire::reply_written(office::notes(file)),
        Request::Words(key, page) => {
            let words = desk.open(file, key).and_then(|it| pdf::words(it, page));
            wire::reply_written(words)
        }
        Request::Part(key, page, part) => wire::reply(
            desk.open(file, key)
                .and_then(|it| pdf::draw(it, page, part)),
        ),
    }
}
