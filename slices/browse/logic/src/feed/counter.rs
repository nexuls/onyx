//! [`Counter`]: counts what is in the folders of a folder, on a thread of its own.
//!
//! Each of them may be on a drive that sleeps, or be so full that counting takes a
//! while. The list must not wait for that. The counts arrive a little later, the
//! topmost first, and again when entries come or go.

use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use onyx_core::{AbsPath, Children, EntryName};
use onyx_fs::{FoldersWatch, count_children};
use onyx_platform::volumes::mounts;

/// Counts are passed on in groups, since each group sorts and draws the list anew.
const GROUP: Duration = Duration::from_millis(60);
/// A program that fills a folder is not counted after at each step.
const REST: Duration = Duration::from_millis(150);
/// More folders than this are counted, but not watched. Nobody sees so many at
/// once, and the watches of the system are for all programs.
const MOST_WATCHED: usize = 1000;

type Counted = Vec<(EntryName, Option<Children>)>;

enum Message {
    Wanted(Vec<EntryName>),
    /// Something came into this folder, or left it.
    Changed(EntryName),
    Close,
}

/// Counts until it is dropped.
#[derive(Debug)]
pub(super) struct Counter {
    messages: Sender<Message>,
    /// Ends a count that takes long.
    closed: Arc<AtomicBool>,
}

impl Counter {
    /// Counts for the folders inside `around`. `tell` is called on another thread.
    pub(super) fn new(around: AbsPath, tell: impl FnMut(Counted) + Send + 'static) -> Self {
        let closed = Arc::new(AtomicBool::new(false));
        let (messages, inbox) = channel();
        let work = Work {
            around,
            inbox,
            messages: messages.clone(),
            closed: Arc::clone(&closed),
            queue: VecDeque::new(),
            watched: HashSet::new(),
            tell,
        };
        let thread = thread::Builder::new().name("folder counter".into());
        if let Err(error) = thread.spawn(move || work.run()) {
            // The list is complete without the counts.
            log::warn!("could not start a thread that counts: {error}");
        }
        Self { messages, closed }
    }

    /// Asks for these folders, in this order.
    pub(super) fn count(&self, folders: Vec<EntryName>) {
        if !folders.is_empty() {
            // Fails only if the thread could not start.
            let _ = self.messages.send(Message::Wanted(folders));
        }
    }
}

impl Drop for Counter {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
        let _ = self.messages.send(Message::Close);
    }
}

struct Work<T> {
    around: AbsPath,
    inbox: Receiver<Message>,
    /// Handed to the watch.
    messages: Sender<Message>,
    closed: Arc<AtomicBool>,
    queue: VecDeque<EntryName>,
    watched: HashSet<EntryName>,
    tell: T,
}

impl<T: FnMut(Counted)> Work<T> {
    fn run(mut self) {
        let mut watch = self.watch();
        while let Ok(message) = self.inbox.recv() {
            if matches!(message, Message::Changed(_)) {
                thread::sleep(REST);
            }
            self.accept(message);
            // New every time, since something may be mounted meanwhile.
            let mounts = mounts();
            let mut group = Counted::new();
            let mut pause = GROUP;
            let mut next = Instant::now() + pause;
            loop {
                while let Ok(message) = self.inbox.try_recv() {
                    self.accept(message);
                }
                if self.closed.load(Ordering::Acquire) {
                    return;
                }
                let Some(name) = self.queue.pop_front() else {
                    break;
                };
                let folder = self.around.join(&name);
                // Looking there would wait for another computer.
                if mounts.slow.contains(&folder) || mounts.waiting.contains(&folder) {
                    continue;
                }
                // Before counting, or a change between the two would be missed.
                self.follow(&mut watch, &name, &folder);
                let goes_on = || !self.closed.load(Ordering::Acquire);
                group.push((name, count_children(&folder, goes_on)));
                if Instant::now() >= next {
                    (self.tell)(std::mem::take(&mut group));
                    pause *= 2;
                    next = Instant::now() + pause;
                }
            }
            if !group.is_empty() {
                (self.tell)(group);
            }
        }
    }

    fn accept(&mut self, message: Message) {
        let names = match message {
            Message::Wanted(names) => names,
            Message::Changed(name) => vec![name],
            Message::Close => return,
        };
        let waiting: HashSet<_> = self.queue.iter().cloned().collect();
        let new = names.into_iter().filter(|name| !waiting.contains(name));
        self.queue.extend(new);
    }

    /// Without a watch the counts are right until something changes. They are made
    /// again when the folder is listed again.
    fn watch(&self) -> Option<FoldersWatch> {
        let messages = self.messages.clone();
        let watch = FoldersWatch::start(move |folder: &Path| {
            let name = folder.file_name().map(EntryName::parse);
            if let Some(Ok(name)) = name {
                let _ = messages.send(Message::Changed(name));
            }
        });
        watch.unwrap_or_else(|error| {
            log::warn!("folders are counted once only: {error}");
            None
        })
    }

    fn follow(&mut self, watch: &mut Option<FoldersWatch>, name: &EntryName, folder: &AbsPath) {
        let Some(watch) = watch else { return };
        let known = self.watched.contains(name);
        // Again for a known one, since another folder may have its name now.
        if (known || self.watched.len() < MOST_WATCHED) && watch.add(folder).is_ok() {
            self.watched.insert(name.clone());
        }
    }
}
