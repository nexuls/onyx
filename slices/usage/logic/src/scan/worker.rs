//! What each thread of a scan does: takes a folder that waits, reads it, adds what it found.

use std::collections::HashSet;
use std::ops::ControlFlow;
use std::sync::PoisonError;

use onyx_core::{AbsPath, ByteSize};
use onyx_fs::{Weighed, WeighedKind, weigh_folder};
use onyx_platform::volumes::Joined;

use super::{Progress, Shared};
use crate::tree::{Growing, NodeId, Reach, Seed, UsageTree};

/// Which folders belong to what is analysed.
pub(super) struct Wanted(Joined);

impl Wanted {
    pub(super) const fn new(joined: Joined) -> Self {
        Self(joined)
    }

    /// `volume` is where the folder is, `around` where the one is that it is in.
    fn reach(&self, folder: &AbsPath, volume: u64, around: u64) -> Reach {
        let is_part = || self.0.parts.contains(folder);
        if self.0.again.contains(folder) || (volume != around && !is_part()) {
            Reach::Elsewhere
        } else {
            Reach::Whole
        }
    }
}

/// A folder that still has to be read.
struct Waiting {
    node: NodeId,
    path: AbsPath,
    volume: u64,
}

/// What was found so far.
pub(super) struct Found {
    pub(super) tree: Growing,
    /// The last one is taken first. That goes into the depth, and keeps the list short.
    waiting: Vec<Waiting>,
    /// How many threads read a folder right now, and may find others in it.
    busy: usize,
    /// Files with several names take their room only once.
    linked: HashSet<(u64, u64)>,
    items: u64,
    size: u64,
    current: AbsPath,
}

impl Found {
    pub(super) fn new(folder: AbsPath, volume: u64) -> Self {
        Self {
            tree: Growing::new(folder.clone(), ByteSize::default(), None),
            waiting: vec![Waiting {
                node: UsageTree::ROOT,
                path: folder.clone(),
                volume,
            }],
            busy: 0,
            linked: HashSet::new(),
            items: 0,
            size: 0,
            current: folder,
        }
    }

    pub(super) fn progress(&self) -> Progress {
        Progress {
            items: self.items,
            size: ByteSize::new(self.size),
            folder: self.current.clone(),
        }
    }

    fn add(&mut self, folder: &Waiting, found: Vec<Weighed>, is_whole: bool, wanted: &Wanted) {
        let mut entered = Vec::new();
        let mut seeds = Vec::with_capacity(found.len());
        // Small files get no node, so the nodes are matched with what was not small.
        for it in found {
            self.items += 1;
            let mut size = it.size;
            let reach = match it.kind {
                WeighedKind::Folder { volume } => {
                    let path = folder.path.join(&it.name);
                    let reach = wanted.reach(&path, volume, folder.volume);
                    entered.push((reach == Reach::Whole).then_some((path, volume)));
                    Some(reach)
                }
                WeighedKind::File { shared } => {
                    if shared.is_some_and(|file| !self.linked.insert(file)) {
                        size = ByteSize::default();
                    }
                    None
                }
                WeighedKind::Unreadable => {
                    self.tree.missed();
                    None
                }
            };
            if reach == Some(Reach::Elsewhere) {
                size = ByteSize::default();
            }
            self.size += size.bytes();
            seeds.push(Seed {
                name: it.name,
                size,
                modified: it.modified,
                folder: reach,
            });
        }
        // Folders first, so that their nodes are the first ones too.
        seeds.sort_by_key(|seed| seed.folder.is_none());
        let nodes = self.tree.add(folder.node, seeds);
        for (node, entered) in nodes.into_iter().zip(entered) {
            if let Some((path, volume)) = entered {
                self.waiting.push(Waiting { node, path, volume });
            }
        }
        if !is_whole {
            self.tree.unreadable(folder.node);
        }
    }
}

impl Shared<'_> {
    /// Runs until no folder waits, or the scan is cancelled.
    pub(super) fn work(&self) {
        while let Some(folder) = self.next() {
            let mut inside = Vec::new();
            let read = weigh_folder(&folder.path, |it| {
                inside.push(it);
                self.control.go_on()
            });
            let mut found = self.lock();
            found.add(&folder, inside, read.is_ok(), &self.wanted);
            found.busy -= 1;
            drop(found);
            self.changed.notify_all();
        }
        self.ended.notify_all();
    }

    fn next(&self) -> Option<Waiting> {
        let mut found = self.lock();
        loop {
            if self.control.go_on() == ControlFlow::Break(()) {
                return None;
            }
            if let Some(folder) = found.waiting.pop() {
                found.busy += 1;
                found.current.clone_from(&folder.path);
                return Some(folder);
            }
            if found.busy == 0 {
                return None;
            }
            let waited = self.changed.wait(found);
            found = waited.unwrap_or_else(PoisonError::into_inner);
        }
    }
}
