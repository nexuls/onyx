//! [`FileClipboard`]: copies and cuts files, also to and from other apps.
//!
//! GPUI can only put text and pictures on the clipboard of Linux, so this talks
//! to the system itself; see `.agents/decisions/0004-file-clipboard.md`.
//!
//! A system may refuse, or not say whether files were copied or cut. What was
//! written last is therefore also kept here, so that pasting inside Onyx always
//! works.

use std::sync::{Mutex, PoisonError};

use onyx_core::{AbsPath, NonEmpty};

#[cfg(target_os = "linux")]
mod format;
mod native;
mod service;
#[cfg(target_os = "linux")]
mod wayland;

pub use service::{ClipboardService, PrivateClipboard};

/// What pasting does with the files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    /// The files stay where they are, too.
    Copy,
    /// The files were cut.
    Move,
}

/// Files on the clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileClip {
    /// Copied or cut.
    pub intent: Intent,
    /// The files, in the order they were chosen.
    pub items: NonEmpty<AbsPath>,
}

/// Why the system did not take or give files.
#[derive(Debug, thiserror::Error)]
#[error("the clipboard of the system does not work: {0}")]
pub struct ClipboardError(String);

/// The clipboard of the system. Every call may block while other apps answer.
#[derive(Default)]
pub struct FileClipboard {
    inside: Mutex<Inside>,
}

#[derive(Default)]
struct Inside {
    last: Option<FileClip>,
    native: native::Native,
}

impl FileClipboard {
    /// Puts files on the clipboard.
    ///
    /// # Errors
    ///
    /// Fails when only Onyx itself will be able to paste them.
    pub fn write(&self, clip: &FileClip) -> Result<(), ClipboardError> {
        let mut inside = self.lock();
        inside.last = Some(clip.clone());
        #[cfg(target_os = "linux")]
        if wayland::is_used() {
            return wayland::write(clip);
        }
        inside.native.write(clip)
    }

    /// The files on the clipboard. `None` when there is something else on it.
    pub fn read(&self) -> Option<FileClip> {
        let mut inside = self.lock();
        #[cfg(target_os = "linux")]
        if wayland::is_used() {
            return inside.or_last(wayland::read());
        }
        let found = inside.native.read();
        let found = found.map(|items| {
            let items = items?;
            // This way does not say whether files were cut, and names the
            // targets of links. If the files are ours, we know better.
            let ours = inside.last.clone().filter(|last| resolves_to(last, &items));
            Some(ours.unwrap_or(FileClip {
                intent: Intent::Copy,
                items,
            }))
        });
        inside.or_last(found)
    }

    /// Forgets files that were cut, once they are pasted. Whatever else was put
    /// on the clipboard since then stays.
    pub fn moved(&self, clip: &FileClip) {
        if clip.intent != Intent::Move || self.read().as_ref() != Some(clip) {
            return;
        }
        let mut inside = self.lock();
        inside.last = None;
        #[cfg(target_os = "linux")]
        if wayland::is_used() {
            return wayland::clear();
        }
        inside.native.clear();
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inside> {
        // Nothing is ever half changed, so a panic elsewhere does no harm.
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Inside {
    /// Without an answer from the system, what Onyx itself wrote has to do.
    fn or_last(&self, found: Result<Option<FileClip>, ClipboardError>) -> Option<FileClip> {
        found.unwrap_or_else(|error| {
            log::warn!("{error}");
            self.last.clone()
        })
    }
}

fn resolves_to(clip: &FileClip, items: &NonEmpty<AbsPath>) -> bool {
    let resolve = |path: &AbsPath| path.as_path().canonicalize().ok();
    let ours: Vec<_> = clip.items.iter().filter_map(resolve).collect();
    items.iter().map(AbsPath::as_path).eq(ours.iter())
}
