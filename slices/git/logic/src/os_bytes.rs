//! Turns what git writes into names for the operating system.

use std::ffi::OsString;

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
