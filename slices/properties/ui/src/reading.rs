//! Reads what is known of files, on a thread of its own.

use std::sync::Arc;

use async_channel::Receiver;
use onyx_core::{AbsPath, NonEmpty};
use onyx_properties::{AppService, Facts};

/// The answer, or the reason in words. Without a thread none comes.
pub(crate) type Answer = Result<Box<Facts>, String>;

/// Begins to read. A drive that is gone may never answer, so nobody may wait for it.
pub(crate) fn read(items: NonEmpty<AbsPath>, apps: Arc<dyn AppService>) -> Receiver<Answer> {
    let (sender, answer) = async_channel::bounded(1);
    let thread = std::thread::Builder::new().name("properties".into());
    let reading = thread.spawn(move || {
        let facts = Facts::read(&items, &*apps).map(Box::new);
        let answer = facts.map_err(|error| format!("Nothing can be shown: {error}."));
        // Nobody listens any more if the view was closed.
        let _ = sender.send_blocking(answer);
    });
    if let Err(error) = reading {
        log::warn!("nobody reads properties: {error}");
    }
    answer
}
