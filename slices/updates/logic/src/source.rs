//! [`Source`]: where releases come from.

use onyx_core::{ByteSize, links};

use crate::download::Download;
use crate::offer::{self, Offer, SIGNATURE, SUMS};
use crate::{Installed, Key, Trouble, Version, fetch};

/// A list of releases with much to say about each has about a tenth of it.
const LONGEST_LIST: u64 = 8 << 20;
/// The list of checksums, or its signature.
const LONGEST_SUMS: u64 = 64 << 10;
/// Onyx has about a tenth of it. Whatever says that it is larger is no version of it.
const LARGEST: ByteSize = ByteSize::new(1 << 30);

/// Where releases are, and whose signature counts.
#[derive(Clone, Debug)]
pub struct Source {
    /// Answers with the list of releases, the last first.
    list: String,
    /// The files are below, in a folder for each tag.
    files: String,
    /// Pages for people are below, one for each tag.
    pages: String,
    key: Option<Key>,
}

impl Source {
    /// Our own releases.
    #[must_use]
    pub fn github() -> Self {
        Self {
            list: links::RELEASE_LIST.into(),
            files: format!("{}/download", links::RELEASES),
            pages: format!("{}/tag", links::RELEASES),
            key: Key::built_in(),
        }
    }

    /// A server for tests: the list is `releases.json`, the files are below `download`.
    #[must_use]
    pub fn at(server: &str, key: Key) -> Self {
        Self {
            list: format!("{server}/releases.json"),
            files: format!("{server}/download"),
            pages: format!("{server}/tag"),
            key: Some(key),
        }
    }

    /// Asks for the newest version, and tells about it if it is newer than `own`. Blocks.
    ///
    /// # Errors
    ///
    /// Fails if the server cannot be reached or understood.
    pub fn look(
        &self,
        own: Version,
        installed: &Installed,
        tests: bool,
    ) -> Result<Option<Offer>, Trouble> {
        let answer = fetch::text(&self.list, LONGEST_LIST)?;
        let mut offer = offer::newest(&answer, own, installed, tests, &self.pages)?;
        if let Some(offer) = &mut offer {
            // What cannot be checked is not loaded.
            let usable = offer.package.take().filter(|_| self.key.is_some());
            offer.package = usable.filter(|package| package.size <= LARGEST);
        }
        Ok(offer)
    }

    /// Loads what replaces this copy, and checks it. `goes_on` hears which part is there,
    /// from 0 to 1, and can end it. Blocks.
    ///
    /// # Errors
    ///
    /// Fails if it cannot be loaded, or if it is not ours. Nothing is left behind then.
    pub fn load(
        &self,
        offer: &Offer,
        installed: &Installed,
        mut goes_on: impl FnMut(f32) -> bool,
    ) -> Result<Download, Trouble> {
        let package = offer.package.as_ref().ok_or(Trouble::NotSigned)?;
        let key = self.key.ok_or(Trouble::NotSigned)?;
        let mut download = Download::prepare(&package.name, installed)?;
        let address = |name: &str| format!("{}/v{}/{name}", self.files, offer.version);
        // First what is small. Without it the rest would be in vain.
        let sums = fetch::text(&address(SUMS), LONGEST_SUMS)?;
        let signature = fetch::text(&address(SIGNATURE), LONGEST_SUMS)?;
        download.expect(key.sum_of(&package.name, &sums, &signature)?);
        let size = package.size.bytes().max(1);
        let file = download.create()?;
        fetch::load(&address(&package.name), size, &file, |length| {
            #[allow(clippy::cast_precision_loss, reason = "a bar needs no more")]
            let part = length as f32 / size as f32;
            goes_on(part)
        })?;
        drop(file);
        download.check()?;
        Ok(download)
    }
}

#[cfg(test)]
mod tests;
