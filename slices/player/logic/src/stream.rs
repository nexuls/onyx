//! [`Stream`]: pictures or sound on their way from the decoder, on a thread of their own.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::decoder::{Opened, PlayError};
use crate::queue::Queue;

/// What runs, until somebody ends it.
type Running = Mutex<Option<Box<dyn Send>>>;

/// Dropping it ends the decoder.
pub(crate) struct Stream<T> {
    pub(crate) queue: Arc<Queue<T>>,
    running: Arc<Running>,
    error: Arc<Mutex<Option<PlayError>>>,
    has_grown: Arc<AtomicBool>,
}

impl<T: Send + 'static> Stream<T> {
    /// `open` may block, and `read` takes one item from what it gave.
    pub(crate) fn start(
        room: usize,
        open: impl FnOnce() -> Result<Opened, PlayError> + Send + 'static,
        mut read: impl FnMut(&mut dyn Read) -> Option<T> + Send + 'static,
    ) -> Self {
        let queue = Arc::new(Queue::new(room));
        let running: Arc<Running> = Arc::default();
        let error = Arc::default();
        let has_grown: Arc<AtomicBool> = Arc::default();
        let stream = Self {
            queue: Arc::clone(&queue),
            running: Arc::clone(&running),
            error: Arc::clone(&error),
            has_grown: Arc::clone(&has_grown),
        };
        let work = move || {
            match open() {
                Ok(mut opened) => {
                    *lock(&running) = Some(opened.running);
                    // Somebody may have gone on while it was opened.
                    if queue.is_abandoned() {
                        lock(&running).take();
                    }
                    while let Some(item) = read(&mut *opened.output) {
                        if !queue.push(item) {
                            break;
                        }
                    }
                    has_grown.store(opened.growing.has_grown(), Ordering::Relaxed);
                }
                Err(why) => *lock(&error) = Some(why),
            }
            queue.finish();
        };
        let thread = std::thread::Builder::new().name("player-stream".into());
        if let Err(why) = thread.spawn(work) {
            stream.queue.finish();
            *lock(&stream.error) = Some(why.into());
        }
        stream
    }

    /// Whether the file was longer at the end than at the beginning.
    pub(crate) fn has_grown(&self) -> bool {
        self.has_grown.load(Ordering::Relaxed)
    }

    /// Why it did not begin.
    pub(crate) fn error(&self) -> Option<PlayError> {
        lock(&self.error).take()
    }
}

impl<T> Drop for Stream<T> {
    fn drop(&mut self) {
        self.queue.abandon();
        let Some(running) = lock(&self.running).take() else {
            return;
        };
        // Waiting for the end of a program takes some milliseconds. Without a thread it is
        // dropped here, which only takes longer.
        let ending = std::thread::Builder::new().name("player-end".into());
        let _ = ending.spawn(move || drop(running));
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Fills a buffer. False at the end, also if that is in the middle of it.
pub(crate) fn fill(from: &mut dyn Read, buffer: &mut [u8]) -> bool {
    from.read_exact(buffer).is_ok()
}
