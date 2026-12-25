//! Turns what git writes into names for the operating system.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};

/// Every byte is allowed in a name on Unix.
#[cfg(unix)]
#[expect(clippy::unnecessary_wraps, reason = "fails on Windows")]
pub(crate) fn os_string(bytes: &[u8]) -> Option<OsString> {
    use std::os::unix::ffi::OsStringExt as _;
    Some(OsString::from_vec(bytes.to_vec()))
}

/// Git for Windows writes UTF-8, whatever the system uses.
#[cfg(not(unix))]
pub(crate) fn os_string(bytes: &[u8]) -> Option<OsString> {
    String::from_utf8(bytes.to_vec()).ok().map(OsString::from)
}

/// The way back, for names that did not come from git.
#[cfg(unix)]
pub(crate) fn os_bytes(name: &OsStr) -> Cow<'_, [u8]> {
    use std::os::unix::ffi::OsStrExt as _;
    name.as_bytes().into()
}

/// What is no Unicode is replaced, since git could not write it either.
#[cfg(not(unix))]
pub(crate) fn os_bytes(name: &OsStr) -> Cow<'_, [u8]> {
    match name.to_string_lossy() {
        Cow::Borrowed(text) => text.as_bytes().into(),
        Cow::Owned(text) => text.into_bytes().into(),
    }
}

/// The parts of a list in which each one ends with NUL.
pub(crate) fn records(answer: &[u8]) -> impl Iterator<Item = &[u8]> {
    let records = answer.split(|byte| *byte == 0);
    records.filter(|record| !record.is_empty())
}
