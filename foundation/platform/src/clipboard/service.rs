//! [`ClipboardService`]: what the rest of the app knows of the clipboard.
//!
//! Tests must neither read nor change the clipboard of whoever runs them, so
//! they get one that lives in memory.

use std::sync::{Mutex, PoisonError};

use super::{ClipboardError, FileClip, FileClipboard, Intent};

/// A clipboard for files. Every call may block while other apps answer.
pub trait ClipboardService: Send + Sync {
    /// Puts files on the clipboard.
    ///
    /// # Errors
    ///
    /// Fails when only Onyx itself will be able to paste them.
    fn write(&self, clip: &FileClip) -> Result<(), ClipboardError>;

    /// The files on the clipboard. `None` when there is something else on it.
    fn read(&self) -> Option<FileClip>;

    /// Forgets files that were cut, once they are pasted. Whatever else was put
    /// on the clipboard since then stays.
    fn moved(&self, clip: &FileClip);
}

impl ClipboardService for FileClipboard {
    fn write(&self, clip: &FileClip) -> Result<(), ClipboardError> {
        Self::write(self, clip)
    }

    fn read(&self) -> Option<FileClip> {
        Self::read(self)
    }

    fn moved(&self, clip: &FileClip) {
        Self::moved(self, clip);
    }
}

/// A clipboard that no other app can see.
#[derive(Debug, Default)]
pub struct PrivateClipboard(Mutex<Option<FileClip>>);

impl PrivateClipboard {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<FileClip>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ClipboardService for PrivateClipboard {
    fn write(&self, clip: &FileClip) -> Result<(), ClipboardError> {
        *self.lock() = Some(clip.clone());
        Ok(())
    }

    fn read(&self) -> Option<FileClip> {
        self.lock().clone()
    }

    fn moved(&self, clip: &FileClip) {
        let mut inside = self.lock();
        if clip.intent == Intent::Move && inside.as_ref() == Some(clip) {
            *inside = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use onyx_core::{AbsPath, NonEmpty};

    use super::*;

    #[test]
    fn only_files_that_were_cut_are_forgotten() {
        let clipboard = PrivateClipboard::default();
        let item = AbsPath::parse(std::env::temp_dir()).unwrap();
        let clip = |intent| FileClip {
            intent,
            items: NonEmpty::one(item.clone()),
        };
        for (intent, stays) in [(Intent::Copy, true), (Intent::Move, false)] {
            clipboard.write(&clip(intent)).unwrap();
            clipboard.moved(&clip(intent));
            assert_eq!(clipboard.read().is_some(), stays);
        }
    }
}
