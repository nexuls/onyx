//! [`Feed`]: keeps the content of the trash current.
//!
//! Every drive has a trash of its own. Those that answer at once are read by one
//! thread and those of other computers by a second one, so that a server that is
//! gone hides only its own files.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use onyx_core::AbsPath;
use onyx_fs::{FolderWatch, Trash, TrashEntry, TrashFolder};
use onyx_platform::volumes::Mounts;

/// Deleting many files changes the trash many times. This short silence means
/// that it is over.
const QUIET: Duration = Duration::from_millis(30);

/// Where to look for things that were thrown away.
#[derive(Clone, Debug)]
pub struct Source {
    /// The trash of the user.
    pub trash: Trash,
    /// Asks the system for the drives, since they come and go. Tests give other
    /// ones, because the drives of whoever runs them are none of their business.
    pub mounts: fn() -> Mounts,
}

enum Signal {
    Look,
    Close,
}

/// An open trash. Dropping it stops the work.
#[derive(Debug)]
pub struct Feed {
    threads: [Sender<Signal>; 2],
}

/// The entries that each thread has found.
type Parts = Arc<Mutex<[Vec<TrashEntry>; 2]>>;

impl Feed {
    /// Starts to list and watch the trash. `publish` is called on other threads
    /// with everything that is in it, first as soon as the fast drives answer.
    pub fn open(
        source: &Source,
        publish: impl Fn(Vec<TrashEntry>) + Clone + Send + 'static,
    ) -> Self {
        let parts = Parts::default();
        let threads = [false, true].map(|slow| {
            let (signals, inbox) = channel();
            let worker = Worker {
                source: source.clone(),
                slow,
                parts: Arc::clone(&parts),
                publish: publish.clone(),
                signals: signals.clone(),
                watched: Vec::new(),
                watches: Vec::new(),
            };
            let thread = thread::Builder::new().name("trash feed".into());
            if let Err(error) = thread.spawn(move || worker.run(&inbox)) {
                log::error!("could not start a thread for the trash: {error}");
            }
            signals
        });
        Self { threads }
    }

    /// Looks again, for when something was thrown away that no watch can see.
    pub fn refresh(&self) {
        self.send(|| Signal::Look);
    }

    fn send(&self, signal: impl Fn() -> Signal) {
        for thread in &self.threads {
            // Fails only if the thread is gone, and then nobody can act on it.
            let _ = thread.send(signal());
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.send(|| Signal::Close);
    }
}

struct Worker<P> {
    source: Source,
    /// Whether this one looks at the drives that may not answer.
    slow: bool,
    parts: Parts,
    publish: P,
    /// Handed to each new watch.
    signals: Sender<Signal>,
    watched: Vec<AbsPath>,
    watches: Vec<FolderWatch>,
}

impl<P: Fn(Vec<TrashEntry>)> Worker<P> {
    fn run(mut self, inbox: &Receiver<Signal>) {
        loop {
            self.look();
            match inbox.recv() {
                Ok(Signal::Look) => {}
                Ok(Signal::Close) | Err(_) => return,
            }
            while let Ok(signal) = inbox.recv_timeout(QUIET) {
                if matches!(signal, Signal::Close) {
                    return;
                }
            }
        }
    }

    fn look(&mut self) {
        let mounts = (self.source.mounts)();
        let folders = if self.slow {
            Trash::new(None).folders(&mounts.slow)
        } else {
            self.source.trash.folders(&mounts.local)
        };
        // Before listing, so that nothing is missed in between.
        self.watch(&folders);
        let lists = folders.iter().map(|folder| {
            let list = folder.list();
            list.unwrap_or_else(|error| {
                log::warn!("a trash cannot be read: {error}");
                Vec::new()
            })
        });
        let found = lists.flatten().collect();
        // Held while publishing, or an older state could arrive last.
        let mut parts = self.parts.lock().unwrap_or_else(PoisonError::into_inner);
        let part = &mut parts[usize::from(self.slow)];
        // The first look of the fast ones is news even if there is nothing.
        if self.slow && *part == found {
            return;
        }
        *part = found;
        (self.publish)(parts.concat());
    }

    fn watch(&mut self, folders: &[TrashFolder]) {
        let wanted: Vec<_> = folders.iter().filter_map(TrashFolder::items).collect();
        if wanted == self.watched {
            return;
        }
        self.watches.clear();
        for folder in &wanted {
            let signals = self.signals.clone();
            let watch = FolderWatch::start(folder, move |_| {
                let _ = signals.send(Signal::Look);
            });
            match watch {
                Ok(watch) => self.watches.push(watch),
                Err(error) => log::warn!("{error}"),
            }
        }
        self.watched = wanted;
    }
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use std::sync::mpsc::channel;

    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn things_that_are_thrown_away_appear() {
        let tree = Tree::new(&["a = 1", "b = 2"]);
        let path = |name| AbsPath::parse(tree.at(name)).unwrap();
        let source = Source {
            trash: Trash::new(Some(path("trash"))),
            mounts: Mounts::default,
        };
        let (sender, contents) = channel();
        let feed = Feed::open(&source, move |entries| {
            let _ = sender.send(entries.len());
        });
        let expect = |wanted| {
            while contents.recv_timeout(Duration::from_secs(10)).unwrap() != wanted {}
        };
        expect(0);
        // There was no trash to watch.
        source.trash.put(&path("a")).unwrap();
        feed.refresh();
        expect(1);
        // From now on there is.
        let item = source.trash.put(&path("b")).unwrap().unwrap();
        expect(2);
        item.restore().unwrap();
        expect(1);
    }
}
