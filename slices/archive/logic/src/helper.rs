//! The helper: a process that is locked in, unpacks one archive, and says what it finds.
//!
//! It runs in the program of the app, which has to ask [`is_helper`] first of all. The
//! functions of the libraries that extract to a folder are never used: they are where most
//! known faults were, and there is no folder here anyway.

use std::fs::File;
use std::io::{self, Read as _, Seek as _};

use onyx_platform::confined::{Limits, Outlet, Program, serve_stream};

use crate::Trouble;
use crate::format::{Outside, outside};
use crate::wire::Request;

mod rar;
mod seven;
mod tar;
mod teller;
mod zip;

use teller::Teller;

/// Makes the app a helper. Nobody has to type it, so it says what it is for.
const ARGUMENT: &str = "--read-archives-for-onyx";

/// Room for a dictionary of [`DICTIONARY`] and for the program, which takes a few hundred
/// megabytes of addresses, though hardly any memory.
const MEMORY: u64 = 2 << 30;

/// The largest dictionary. Archives that need more are rare, and few computers can spare it.
const DICTIONARY: u64 = 1 << 30;

/// Whether this process was started to read archives, and not to show a window.
#[must_use]
pub fn is_helper() -> bool {
    std::env::args_os().nth(1).is_some_and(|it| it == ARGUMENT)
}

/// Reads one archive for the app. Has to be called before there are other threads.
pub fn serve() {
    let limits = Limits {
        memory: MEMORY,
        // It has no files to write to.
        answer: 0,
        readable: Vec::new(),
    };
    serve_stream(&limits, answer);
}

/// What tests of other crates start with, instead of [`ARGUMENT`].
#[cfg(feature = "test-support")]
static PRETENDED: std::sync::OnceLock<&'static [&'static str]> = std::sync::OnceLock::new();

/// For tests of other crates: their program becomes a helper with these arguments.
#[cfg(feature = "test-support")]
pub fn pretend(arguments: &'static [&'static str]) {
    let _ = PRETENDED.set(arguments);
}

/// The running program as a helper.
pub(crate) fn program() -> io::Result<Program> {
    #[cfg(feature = "test-support")]
    if let Some(arguments) = PRETENDED.get() {
        return Program::this(arguments);
    }
    Program::this(&[ARGUMENT])
}

fn answer(mut file: File, request: &[u8], outlet: &mut Outlet) -> io::Result<()> {
    let request: Request = serde_json::from_slice(request)?;
    let teller = Teller::new(outlet);
    let mut start = Vec::new();
    (&file).take(8).read_to_end(&mut start)?;
    file.rewind()?;
    let result = match outside(&start) {
        Outside::Zip => zip::read(teller.counted(file), &request, &teller),
        Outside::SevenZip => seven::read(teller.counted(file), &request, &teller),
        Outside::Rar => rar::read(file, &request, &teller),
        Outside::Packed(packing) => tar::read(teller.counted(file), packing, &request, &teller),
    };
    if let Err(trouble) = result {
        teller.trouble(trouble);
    }
    Ok(())
}

/// What an error of a decoder says about the archive.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "nearly all of them mean damage"
)]
fn trouble_of(error: &io::Error) -> Trouble {
    // The library of zstd has only words for it.
    let is_large = error.kind() == io::ErrorKind::OutOfMemory
        || error.to_string().contains("requires too much memory");
    match error.kind() {
        _ if is_large => Trouble::TooLarge,
        io::ErrorKind::Unsupported => Trouble::Unsupported,
        _ => Trouble::Broken,
    }
}
