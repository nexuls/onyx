//! What a thread does with one file.

use std::fs::{File, Metadata};

use onyx_core::AbsPath;
use onyx_fs::{ChangeError, open_file};
use onyx_platform::confined::Confined;
use onyx_platform::volumes::Place;

use super::asking::{Asked, ask};
use super::{Answer, PreviewError, Shared, Urgency, Work};
use crate::cache::Entry;
use crate::decode::smaller_picture;
use crate::office::{Kept, is_named_office};
use crate::picture::{Decoded, Picture, Side, Unreadable};
use crate::settings::Reach;

/// Nobody wants to wait for such files, or read them again and again, for a small picture.
const LARGEST: u64 = 256 << 20;

impl Shared {
    pub(super) fn read(&self, work: &Work, helper: &mut Confined) -> Answer {
        let file = open_file(&work.path)?;
        let metadata = file.metadata().map_err(ChangeError::from)?;
        self.decode(work, &file, &metadata, work.side, helper)
    }

    pub(super) fn thumbnail(
        &self,
        work: &Work,
        reach: Reach,
        helper: &mut Confined,
    ) -> Result<Picture, PreviewError> {
        let folder = self.place(work, reach)?;
        let file = open_file(&work.path)?;
        let metadata = file.metadata().map_err(ChangeError::from)?;
        if metadata.len() > LARGEST {
            return Err(Unreadable::TooLarge.into());
        }
        let modified = metadata.modified().ok();
        let entry = folder.and_then(|folder| Entry::of(folder, &work.path, modified?));
        if let Some(kept) = entry.as_ref().and_then(|entry| entry.find(work.side))
            // Whatever is wrong with it, the file itself may be fine.
            && let Ok(found) = self.ask(work, &kept, work.side, helper)
        {
            return Ok(found.picture);
        }

        // The first page of an office document, if somebody has looked at it before.
        let pages = is_named_office(&work.path).then(|| Kept::of(&work.path, &file));
        let pages = pages.flatten().and_then(|kept| kept.find());
        let (file, metadata) = match pages {
            Some(pages) => {
                let metadata = pages.metadata().map_err(ChangeError::from)?;
                (pages, metadata)
            }
            None => (file, metadata),
        };
        let kept = entry.zip(Entry::kept_size(work.side));
        let side = kept.as_ref().map_or(work.side, |(_, side)| *side);
        let decoded = self.decode(work, &file, &metadata, side, helper)?;
        let Decoded { picture, original } = decoded;
        // A small one is as quick to read itself.
        if let Some((entry, side)) = kept
            && original.width.max(original.height) > side.get().into()
            && let Err(error) = entry.keep(&picture, side)
        {
            log::debug!("a thumbnail could not be kept: {error}");
        }
        Ok(smaller_picture(picture, work.side))
    }

    /// The folder to keep a small picture in, if one may be kept.
    fn place(&self, work: &Work, reach: Reach) -> Result<Option<&AbsPath>, PreviewError> {
        let store = &self.store;
        // Without a store it matters only where the file is.
        let folder = store.folder.as_ref();
        let place = |path: &AbsPath| (store.place)(path, folder.unwrap_or(&work.path));
        let mut found = place(&work.path);
        if found == Place::Staying {
            // A link can lead to another drive.
            let real = work
                .path
                .as_path()
                .canonicalize()
                .map_err(ChangeError::from)?;
            found = AbsPath::parse(real).map_or(Place::Passing, |real| place(&real));
        }
        match (found, reach) {
            (Place::Staying, _) => Ok(folder),
            (Place::Passing, _) | (Place::Slow, Reach::Everywhere) => Ok(None),
            (Place::Slow, Reach::LocalDrives) => Err(PreviewError::FarAway),
        }
    }

    /// Reads a file that did not fail before.
    fn decode(
        &self,
        work: &Work,
        file: &File,
        metadata: &Metadata,
        side: Side,
        helper: &mut Confined,
    ) -> Answer {
        let mark = (metadata.len(), metadata.modified().ok());
        // Whoever opens a file again wants it tried again.
        if work.urgency != Urgency::Opened
            && let Some((then, reason)) = self.lock().failed.get(&work.path)
            && *then == mark
        {
            return Err((*reason).into());
        }
        let result = self.ask(work, file, side, helper);
        let mut state = self.lock();
        match &result {
            Ok(_) => drop(state.failed.remove(&work.path)),
            // Nobody will see this, and it says nothing about the file.
            Err(PreviewError::Unreadable(_)) if work.wish.is_given_up() => {}
            Err(PreviewError::Unreadable(reason)) => {
                log::debug!("no picture of {}: {reason}", work.path.as_path().display());
                state.failed.insert(work.path.clone(), (mark, *reason));
            }
            Err(
                PreviewError::NotOpened(_)
                | PreviewError::NotFetched(_)
                | PreviewError::NoHelper(_)
                | PreviewError::NoOffice
                | PreviewError::NotConverted(_)
                | PreviewError::Refused
                | PreviewError::FarAway,
            ) => {}
        }
        result
    }

    fn ask(&self, work: &Work, file: &File, side: Side, helper: &mut Confined) -> Answer {
        let given_up = || work.wish.is_given_up() || self.lock().closed;
        let asked = Asked {
            file,
            side,
            time: work.urgency.time(),
        };
        ask(asked, &given_up, helper)
    }
}
