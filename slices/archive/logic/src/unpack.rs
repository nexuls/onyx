//! Writes what comes out of an archive, below one folder that nobody looks into yet.
//!
//! Nothing here follows a link: folders and files are made first, and links at the very
//! end, when nothing is written any more. Whatever is not taken is told by name.

use std::collections::HashSet;
use std::time::SystemTime;

use onyx_core::{AbsPath, Permissions};
use onyx_fs::{
    ChangeError, NewFile, Stamp, WebMark, create_folder, finish_new_folder, second_name, write_link,
};

use crate::limits::{Limits, Verdict};
use crate::target::target_of;
use crate::watcher::{UnpackError, Watcher};
use crate::{ArchivePath, Choice, Entry, Found, Kind, ReadError, Reading, Trouble};

/// So many things that were left out are told by name. The others are counted.
const TOLD: usize = 100;

/// Unpacks everything that a reading gives. `into` has to be empty, and `choice` is what the
/// reading was asked for. Returns how many bytes
/// of the archive the watcher heard of. Problems are told only at the end, since with
/// another password there may be none.
///
/// # Errors
///
/// Fails when nothing of it should be used. A damaged archive is no error if a part of it
/// came out.
pub(crate) fn unpack(
    mut reading: Reading,
    into: &AbsPath,
    choice: Option<&Choice>,
    limits: Limits,
    mark: Option<&WebMark>,
    watcher: &mut dyn Watcher,
) -> Result<u64, UnpackError> {
    let mut work = Work {
        into,
        choice,
        limits,
        mark,
        watcher,
        folders: HashSet::from([into.clone()]),
        dates: Vec::new(),
        links: Vec::new(),
        open: None,
        read: 0,
        some: false,
        problems: Vec::new(),
        untold: 0,
    };
    loop {
        // The watcher waits here while the job is paused, so the helper is not late.
        if work.watcher.go_on().is_break() {
            return Err(ReadError::Stopped.into());
        }
        let watcher = &*work.watcher;
        match reading.next(&|| watcher.go_on().is_break()) {
            Ok(Some(found)) => work.take(found)?,
            Ok(None) => break,
            Err(ReadError::Archive(trouble @ (Trouble::Broken | Trouble::Unsupported)))
                if work.some =>
            {
                work.half_file();
                let words = format!("{trouble}, so there may be more in it");
                work.problems.push(words);
                break;
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(work.end())
}

struct Work<'a> {
    into: &'a AbsPath,
    choice: Option<&'a Choice>,
    limits: Limits,
    /// What Windows shall know of each file.
    mark: Option<&'a WebMark>,
    watcher: &'a mut dyn Watcher,
    /// Those that are there.
    folders: HashSet<AbsPath>,
    /// What folders get at the end, since files in them change their dates.
    dates: Vec<(AbsPath, Option<SystemTime>, Option<Permissions>)>,
    /// Made last. Otherwise a file could be written through one.
    links: Vec<Entry>,
    /// The file whose content comes now, or `None` if it could not be made.
    open: Option<(ArchivePath, NewFile, Option<SystemTime>)>,
    read: u64,
    /// Whether anything is there.
    some: bool,
    problems: Vec<String>,
    /// How many more there were.
    untold: usize,
}

impl Work<'_> {
    fn take(&mut self, found: Found) -> Result<(), UnpackError> {
        match found {
            Found::Entry(entry) => self.entry(entry)?,
            Found::LeftOut(left_out) => self.tell(&left_out.name, left_out.why),
            Found::Content(bytes) => {
                self.check(bytes.len() as u64)?;
                if let Some((path, file, _)) = &mut self.open
                    && let Err(error) = NewFile::write(file, &bytes)
                {
                    let path = path.clone();
                    self.open = None;
                    self.failed(&path, error)?;
                }
            }
            Found::Whole => {
                if let Some((path, file, modified)) = self.open.take() {
                    if let Some(mark) = self.mark {
                        mark.give_to(&path.below(self.into));
                    }
                    // A date that the drive cannot keep is no reason to complain.
                    file.finish(modified);
                    self.some = true;
                }
            }
            Found::Damaged => self.half_file(),
            Found::Read(all) => {
                let more = all.bytes().saturating_sub(self.read);
                self.read = self.read.max(all.bytes());
                let at = self.open.as_ref().map(|(path, ..)| path.below(self.into));
                self.watcher.read(more, at.as_ref().unwrap_or(self.into));
            }
        }
        Ok(())
    }

    fn half_file(&mut self) {
        if let Some((path, file, _)) = self.open.take() {
            drop(file);
            self.tell(&path.to_string(), "it is damaged");
        }
    }

    fn check(&mut self, more: u64) -> Result<(), UnpackError> {
        match self.limits.add(more, self.into) {
            Verdict::Fine => Ok(()),
            Verdict::NoRoom(left) => Err(UnpackError::NoRoom(left)),
            Verdict::Suspicious(size) if self.watcher.accepts(size) => Ok(()),
            Verdict::Suspicious(_) if self.watcher.go_on().is_break() => {
                Err(ReadError::Stopped.into())
            }
            Verdict::Suspicious(_) => Err(UnpackError::TooMuch),
        }
    }

    fn entry(&mut self, entry: Entry) -> Result<(), UnpackError> {
        let at = entry.path.below(self.into);
        let made = match entry.kind {
            Kind::Folder => self.folder(&at).map(|()| {
                self.dates.push((at, entry.modified, entry.permissions));
                self.some = true;
            }),
            Kind::File { .. } => self.around(&at).and_then(|()| {
                let file = NewFile::create(&at, entry.permissions)?;
                self.open = Some((entry.path.clone(), file, entry.modified));
                Ok(())
            }),
            Kind::Link { .. } | Kind::SameAs(_) => {
                self.links.push(entry);
                return Ok(());
            }
            Kind::Special => {
                self.tell(&entry.path.to_string(), "it is a device or a pipe");
                return Ok(());
            }
        };
        made.or_else(|error| self.failed(&entry.path, error))
    }

    /// Makes the folders around something.
    fn around(&mut self, at: &AbsPath) -> Result<(), ChangeError> {
        at.parent().map_or(Ok(()), |folder| self.folder(&folder))
    }

    /// Makes a folder and those around it. One that is there is fine.
    fn folder(&mut self, folder: &AbsPath) -> Result<(), ChangeError> {
        let mut missing = Vec::new();
        let mut next = Some(folder.clone());
        while let Some(folder) = next.filter(|folder| !self.folders.contains(folder)) {
            next = folder.parent();
            missing.push(folder);
        }
        for folder in missing.into_iter().rev() {
            create_folder(&folder).or_else(|error| {
                // Only we write here, and no links, so it is one of ours. On Windows it may
                // have been made with other capitals.
                let is_there = Stamp::of(&folder).is_ok_and(|it| it.is_folder());
                is_there.then_some(()).ok_or(error)
            })?;
            self.folders.insert(folder);
        }
        Ok(())
    }

    /// One thing that did not work is told. If nothing can work any more, that is an error.
    fn failed(&mut self, path: &ArchivePath, error: ChangeError) -> Result<(), UnpackError> {
        if matches!(error, ChangeError::Full | ChangeError::ReadOnly) {
            return Err(error.into());
        }
        self.tell(&path.to_string(), why(error));
        Ok(())
    }

    fn tell(&mut self, name: &str, why: impl std::fmt::Display) {
        if self.problems.len() < TOLD {
            let words = format!("“{name}” was left out: {why}");
            self.problems.push(words);
        } else {
            self.untold += 1;
        }
    }

    fn end(mut self) -> u64 {
        // Second names first, as links may lead to them.
        let links = std::mem::take(&mut self.links);
        let (links, names): (Vec<_>, _) = links
            .into_iter()
            .partition(|entry| matches!(entry.kind, Kind::Link { .. }));
        for entry in names.into_iter().chain(links) {
            if let Err(why) = self.link(&entry) {
                self.tell(&entry.path.to_string(), why);
            } else {
                self.some = true;
            }
        }
        // From below, since a folder changes when one in it is changed.
        self.dates.sort_by(|(one, ..), (other, ..)| other.cmp(one));
        for (folder, modified, permissions) in &self.dates {
            let _ = finish_new_folder(folder, *modified, *permissions);
        }
        if self.untold > 0 {
            let words = format!("{} more were left out", self.untold);
            self.problems.push(words);
        }
        for words in self.problems {
            self.watcher.problem(words);
        }
        self.read
    }

    fn link(&mut self, entry: &Entry) -> Result<(), String> {
        let at = entry.path.below(self.into);
        self.around(&at).map_err(why)?;
        match &entry.kind {
            Kind::Link { target } => {
                let target = target.as_deref().ok_or("it cannot be read")?;
                // Of a choice only that comes out, so a link must not leave it either.
                let around = self.choice.map_or(&[][..], |it| it.around(&entry.path));
                let root = around.iter().fold(self.into.clone(), |at, it| at.join(it));
                let within = entry.path.names()[around.len()..].to_vec();
                let within = ArchivePath::from_names(within).unwrap_or_else(|| entry.path.clone());
                let (target, leads_to) = target_of(&within, target, &root)?;
                // Beside the chosen things are files of the user.
                let choice = self.choice.filter(|it| !it.brings(&leads_to, self.into));
                if choice.is_some() {
                    return Err("it leads to something that was not chosen".into());
                }
                let to_folder = Stamp::of(&leads_to).is_ok_and(|it| it.is_folder());
                write_link(&target, &at, to_folder).map_err(why)
            }
            Kind::SameAs(name) => {
                let file = ArchivePath::parse(name).map_err(|why| why.to_string())?;
                second_name(&file.below(self.into), &at).map_err(why)
            }
            Kind::File { .. } | Kind::Folder | Kind::Special => Ok(()),
        }
    }
}

#[allow(clippy::needless_pass_by_value, reason = "it goes into `map_err`")]
fn why(error: ChangeError) -> String {
    if matches!(error, ChangeError::Exists) {
        return "the name is in the archive twice".into();
    }
    error.to_string()
}
