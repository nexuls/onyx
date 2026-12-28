//! How much may be read and kept, for all threads that make pictures.
//!
//! They hold for the whole app and are changed while work is under way, so they are plain
//! numbers that each thread looks up, and not a part of every question.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::Settings;

const MEGABYTE: u64 = 1 << 20;

static LARGEST: AtomicU64 = AtomicU64::new(256 * MEGABYTE);
static DOCUMENTS: AtomicU64 = AtomicU64::new(512 * MEGABYTE);

impl Settings {
    /// Reads and keeps no more than these settings say from now on.
    pub fn use_limits(&self) {
        let bytes = |megabytes: u32| u64::from(megabytes) * MEGABYTE;
        LARGEST.store(bytes(self.largest.get()), Ordering::Relaxed);
        DOCUMENTS.store(bytes(self.documents.get()), Ordering::Relaxed);
    }
}

/// How large a file may be that gets a small picture, in bytes.
pub(crate) fn largest() -> u64 {
    LARGEST.load(Ordering::Relaxed)
}

/// How much room the pages of all documents may take, in bytes.
pub(crate) fn documents() -> u64 {
    DOCUMENTS.load(Ordering::Relaxed)
}
