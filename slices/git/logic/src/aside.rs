//! Does something short on a thread of its own.
//!
//! Git can block for as long as a disk or a program likes, so it never runs on a thread
//! that others share.

use std::thread;

/// Starts the thread. If the system has no more of them, the work is dropped, and whoever
/// waits for an answer notices that.
pub(crate) fn aside(name: &str, work: impl FnOnce() + Send + 'static) {
    let started = thread::Builder::new().name(name.into()).spawn(work);
    if let Err(error) = started {
        log::error!("could not start a thread for git: {error}");
    }
}
