//! [`Kept`]: settings, and the file they are written to once they rest.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gpui_kit::{App, AppContext as _, Task};
use onyx_core::AbsPath;
use onyx_fs::{SettingsFile, Stored};

/// How long nothing has to change before it is written.
pub(super) const REST: Duration = Duration::from_millis(500);

/// Settings and the file they go to.
pub(super) struct Kept<S> {
    pub(super) now: S,
    /// The value to write next, taken by whoever writes it. Shared, so that the
    /// latest value wins even if two writers should ever meet.
    unsaved: Arc<Mutex<Option<S>>>,
    /// Missing when the system does not say where settings go.
    pub(super) file: Option<Arc<Mutex<SettingsFile<S>>>>,
    waiting: Task<()>,
}

impl<S: Stored + Clone + PartialEq + Send + 'static> Kept<S> {
    /// Blocks while it reads.
    pub(super) fn read(folder: Option<&AbsPath>) -> Self {
        let (file, now) = match folder.map(SettingsFile::open_in) {
            Some((file, settings, problem)) => {
                if let Some(problem) = problem {
                    log::warn!("{problem}");
                }
                (Some(Arc::new(Mutex::new(file))), settings)
            }
            None => (None, S::default()),
        };
        Self {
            now,
            unsaved: Arc::default(),
            file,
            waiting: Task::ready(()),
        }
    }

    pub(super) fn change(&mut self, settings: S, cx: &App) {
        if self.now == settings {
            return;
        }
        self.now = settings.clone();
        *lock(&self.unsaved) = Some(settings);
        let write = self.writer();
        let rest = cx.background_executor().timer(REST);
        // Dropping the last task starts the time again.
        self.waiting = cx.background_spawn(async move {
            rest.await;
            write();
        });
    }

    /// Writes what is not written yet. Blocks.
    pub(super) fn writer(&self) -> impl Fn() + Send + Sync + use<S> {
        let (unsaved, file) = (Arc::clone(&self.unsaved), self.file.clone());
        move || {
            let Some(file) = &file else {
                return;
            };
            // The file first: whoever waits for it then finds the latest value.
            let mut file = lock(file);
            let Some(settings) = lock(&unsaved).take() else {
                return;
            };
            if let Err(error) = file.save(&settings) {
                log::warn!("{} could not be saved: {error}", S::TITLE);
            }
        }
    }
}

/// Nothing is ever half changed here, so a panic elsewhere does no harm.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
