//! [`Tree`]: what is in an archive as folders, though it is only a list.
//!
//! Many archives name just their files, so folders are made up as they are needed. It grows
//! while the archive is read, and what has a place keeps its [`Id`].

use std::collections::HashMap;
use std::time::SystemTime;

use onyx_core::{ByteSize, Category, EntryName, NameKey};
use onyx_fs::category_by_name;

use crate::{ArchivePath, Entry, Kind};

mod looking;
mod order;

pub use order::{By, Order};

/// Something in one tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(u32);

/// Everything in an archive.
#[derive(Clone, Debug)]
pub struct Tree {
    /// The first one is the archive itself.
    things: Vec<Thing>,
    places: HashMap<(Id, EntryName), Id>,
    has_locked: bool,
}

/// A file, a folder, or something else in an archive.
#[derive(Clone, Debug)]
pub struct Thing {
    /// `None` for the archive itself.
    name: Option<EntryName>,
    /// In lower case, to find it.
    folded: Box<str>,
    key: NameKey,
    around: Id,
    /// What it is.
    pub nature: Nature,
    /// When it was changed last, if the archive says so.
    pub modified: Option<SystemTime>,
    /// Whether its content needs a password.
    pub locked: bool,
}

/// What a thing is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Nature {
    /// A folder.
    Folder(Inside),
    /// A file.
    File {
        /// How long it is unpacked, if the archive says so.
        size: Option<ByteSize>,
        /// The file of which this is another name.
        same_as: Option<ArchivePath>,
    },
    /// A link.
    Link,
    /// A device, a pipe or the like, which is never made.
    Special,
}

/// What is in a folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inside {
    things: Vec<Id>,
    /// How many files are in it and in all folders below.
    pub files: u64,
    /// How large they are together, as far as that is known.
    pub size: ByteSize,
}

impl Thing {
    fn new(name: Option<EntryName>, around: Id, nature: Nature) -> Self {
        let folded = name.as_ref().map(|name| name.display().to_string());
        let folded = folded.unwrap_or_default().to_lowercase();
        Self {
            key: NameKey::new(&folded),
            folded: folded.into(),
            name,
            around,
            nature,
            modified: None,
            locked: false,
        }
    }

    /// What it is called. `None` for the archive itself.
    #[must_use]
    pub const fn name(&self) -> Option<&EntryName> {
        self.name.as_ref()
    }

    /// Whether it is a folder.
    #[must_use]
    pub const fn is_folder(&self) -> bool {
        matches!(self.nature, Nature::Folder(_))
    }

    /// What kind of file it seems to be. Only its name can tell.
    #[must_use]
    pub fn category(&self) -> Category {
        match (&self.nature, &self.name) {
            (Nature::Folder(_), _) => Category::Folder,
            (Nature::File { .. }, Some(name)) => category_by_name(name),
            (Nature::File { .. }, None) | (Nature::Link | Nature::Special, _) => Category::Other,
        }
    }

    /// Its size, or that of everything in it.
    #[must_use]
    pub const fn size(&self) -> Option<ByteSize> {
        match &self.nature {
            Nature::Folder(inside) => Some(inside.size),
            Nature::File { size, .. } => *size,
            Nature::Link | Nature::Special => None,
        }
    }
}

impl Default for Tree {
    fn default() -> Self {
        let nature = Nature::Folder(Inside::default());
        Self {
            things: vec![Thing::new(None, Self::TOP, nature)],
            places: HashMap::new(),
            has_locked: false,
        }
    }
}

impl Tree {
    /// The archive itself.
    pub const TOP: Id = Id(0);

    /// Finds a place for an entry. If its name is taken already the first one stays, as it
    /// does when the archive is unpacked.
    pub fn add(&mut self, entry: Entry) {
        self.has_locked |= entry.locked;
        let names = entry.path.names();
        let (name, folders) = names.split_last().unwrap_or_else(|| unreachable!());
        let mut around = Self::TOP;
        for folder in folders {
            let empty = Nature::Folder(Inside::default());
            let (id, _) = self.place(around, folder, empty);
            if !self.get(id).is_folder() {
                return;
            }
            around = id;
        }
        let nature = match entry.kind {
            Kind::Folder => Nature::Folder(Inside::default()),
            Kind::File { size } => Nature::File {
                size,
                same_as: None,
            },
            Kind::SameAs(target) => Nature::File {
                size: None,
                same_as: ArchivePath::parse(&target).ok(),
            },
            Kind::Link { .. } => Nature::Link,
            Kind::Special => Nature::Special,
        };
        let is_folder = matches!(nature, Nature::Folder(_));
        let size = match &nature {
            Nature::File { size, .. } => Some(size.map_or(0, ByteSize::bytes)),
            Nature::Folder(_) | Nature::Link | Nature::Special => None,
        };
        let (id, is_new) = self.place(around, name, nature);
        let thing = &mut self.things[id.0 as usize];
        // A folder may be named after the files in it.
        if is_new || is_folder && thing.is_folder() && thing.modified.is_none() {
            (thing.modified, thing.locked) = (entry.modified, entry.locked);
        }
        if let Some(size) = size.filter(|_| is_new) {
            self.add_file(around, size);
        }
    }

    /// What has this name in a folder, or else a new thing. Says whether it is new.
    fn place(&mut self, around: Id, name: &EntryName, nature: Nature) -> (Id, bool) {
        let place = (around, name.clone());
        if let Some(id) = self.places.get(&place) {
            return (*id, false);
        }
        // There is a limit for entries, and one for the length of their names.
        let Ok(id) = u32::try_from(self.things.len()).map(Id) else {
            return (Self::TOP, false);
        };
        let thing = Thing::new(Some(name.clone()), around, nature);
        self.things.push(thing);
        self.places.insert(place, id);
        if let Nature::Folder(inside) = &mut self.things[around.0 as usize].nature {
            inside.things.push(id);
        }
        (id, true)
    }

    /// One more file is in this folder, and so in all around it.
    fn add_file(&mut self, mut folder: Id, size: u64) {
        loop {
            let thing = &mut self.things[folder.0 as usize];
            if let Nature::Folder(inside) = &mut thing.nature {
                inside.files += 1;
                inside.size = ByteSize::new(inside.size.bytes().saturating_add(size));
            }
            if folder == Self::TOP {
                return;
            }
            folder = thing.around;
        }
    }

    /// Looks something up. An id of another tree gives something else.
    #[must_use]
    pub fn get(&self, id: Id) -> &Thing {
        self.things.get(id.0 as usize).unwrap_or(&self.things[0])
    }

    /// How many things there are.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.things.len()
    }

    /// Whether something in it needs a password.
    #[must_use]
    pub const fn has_locked(&self) -> bool {
        self.has_locked
    }

    /// What everything is together.
    #[must_use]
    pub fn all(&self) -> &Inside {
        const NOTHING: &Inside = &Inside {
            things: Vec::new(),
            files: 0,
            size: ByteSize::new(0),
        };
        match &self.things[0].nature {
            Nature::Folder(inside) => inside,
            Nature::File { .. } | Nature::Link | Nature::Special => NOTHING,
        }
    }

    /// The folder in which something lies.
    #[must_use]
    pub fn around(&self, id: Id) -> Id {
        self.get(id).around
    }
}

#[cfg(test)]
mod tests;
