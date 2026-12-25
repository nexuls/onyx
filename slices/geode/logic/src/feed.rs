//! [`Feed`]: lists the unfolded folders and follows their changes.
//!
//! One thread serves the whole tree. The folders of a tree nearly always lie on
//! one drive, so a drive that hangs would stop all of them in any case.

use std::sync::mpsc::{Sender, channel};
use std::thread;

use onyx_core::AbsPath;
use onyx_fs::FolderError;

use crate::Listing;

mod worker;

use worker::Worker;

/// What a folder holds now.
#[derive(Clone, Debug)]
pub struct News {
    /// Which folder.
    pub folder: AbsPath,
    /// Its entries, or why they cannot be read.
    pub listing: Result<Listing, FolderError>,
}

enum Signal {
    /// List and watch a folder.
    Open(AbsPath),
    /// Leave it alone again.
    Close(AbsPath),
    /// Something in it changed.
    Changed(AbsPath),
    /// It may be another folder now, so the watch has to be renewed as well.
    Replaced(AbsPath),
    /// List everything again.
    Refresh,
    End,
}

/// Follows some folders. Dropping it stops the work.
#[derive(Debug)]
pub struct Feed {
    signals: Sender<Signal>,
}

impl Feed {
    /// Starts without a folder. `publish` is called on another thread, each time
    /// that a folder was listed and is not as before.
    pub fn start(publish: impl FnMut(News) + Send + 'static) -> Self {
        let (signals, inbox) = channel();
        let worker = Worker::new(publish, signals.clone(), inbox);
        let thread = thread::Builder::new().name("tree feed".into());
        if let Err(error) = thread.spawn(move || worker.run()) {
            log::error!("could not start a thread for a tree: {error}");
        }
        Self { signals }
    }

    /// Lists a folder, and follows it from now on.
    pub fn open(&self, folder: AbsPath) {
        self.send(Signal::Open(folder));
    }

    /// No longer follows a folder.
    pub fn close(&self, folder: AbsPath) {
        self.send(Signal::Close(folder));
    }

    /// Lists every folder again, for drives that do not report changes.
    pub fn refresh(&self) {
        self.send(Signal::Refresh);
    }

    fn send(&self, signal: Signal) {
        // Fails only if the thread is gone, and then nobody can act on it.
        let _ = self.signals.send(signal);
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.send(Signal::End);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    use onyx_testkit::Tree as Disk;

    use super::*;

    /// Waits until a folder holds these names, whatever comes before.
    #[track_caller]
    fn expect(news: &Receiver<News>, folder: &AbsPath, wanted: &[&str]) {
        loop {
            let news = news.recv_timeout(Duration::from_secs(5)).expect("news");
            let names: Vec<_> = match &news.listing {
                Ok(listing) => listing
                    .iter()
                    .map(|entry| entry.name.display().to_string())
                    .collect(),
                Err(_) => vec!["failed".into()],
            };
            if news.folder == *folder && names == wanted {
                return;
            }
        }
    }

    #[test]
    fn open_folders_are_followed() {
        let disk = Disk::new(&["docs/", "docs/a"]);
        let (sender, news) = channel();
        let feed = Feed::start(move |news| {
            // The test may have ended.
            let _ = sender.send(news);
        });
        let (root, docs) = (disk.path(), AbsPath::parse(disk.at("docs")).unwrap());
        feed.open(root.clone());
        feed.open(docs.clone());
        expect(&news, &root, &["docs"]);
        expect(&news, &docs, &["a"]);
        disk.write("docs/b", "");
        expect(&news, &docs, &["a", "b"]);

        // Gone, and back again.
        disk.remove("docs");
        expect(&news, &docs, &["failed"]);
        disk.write("docs/c", "");
        expect(&news, &docs, &["c"]);

        feed.close(docs);
        disk.write("docs/d", "");
        disk.write("last", "");
        // Older news of the root may come first, but none of the closed folder.
        loop {
            let news = news.recv_timeout(Duration::from_secs(5)).expect("news");
            assert_eq!(news.folder, root);
            if news.listing.unwrap().iter().count() == 2 {
                break;
            }
        }
    }
}
