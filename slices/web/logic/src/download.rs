//! [`Download`]: an engine from the makers of Chromium, for those who have none.
//!
//! They publish a small build of Chromium that draws pages without a window. It is loaded
//! only when the user asks for it, straight from them and encrypted on the way, and lies in
//! the folder of Onyx. It does not renew itself, so the settings offer newer versions.

use std::fs::{File, OpenOptions};
use std::io::{self, Read as _, Seek as _};
use std::path::{Path, PathBuf};

use onyx_core::{AbsPath, ByteSize};
use onyx_fs::own_folder;
use onyx_platform::browsing::downloaded;
use onyx_platform::web::{self, Limits, LoadError, Patience, Redirection};
use serde_json::Value;
use zip::ZipArchive;

use crate::Locations;
use crate::locations::join;

/// The newest version that they call stable.
const LIST: &str = "https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json";
/// Where the files are. Whatever the list says, nothing is loaded from elsewhere.
const FILES: &str = "https://storage.googleapis.com/chrome-for-testing-public/";
/// What they call it, and the name of the program in it.
const KIND: &str = "chrome-headless-shell";

const LONGEST_LIST: u64 = 4 << 20;
/// It has about 130 MB, and three times that when it is unpacked.
const LARGEST: u64 = 1 << 30;

/// Our note of which one it is.
const VERSION: &str = "onyx-version";

/// Why there is no engine, although the user asked for one.
#[derive(Debug, thiserror::Error)]
pub enum Trouble {
    /// There is none for this kind of computer.
    #[error("there is no such engine for this computer")]
    NoneForThis,
    /// The program that loads files is missing.
    #[error("the program curl is missing")]
    NoCurl,
    /// No connection, or the server does not answer.
    #[error("the server could not be reached")]
    NoAnswer,
    /// Something else arrived.
    #[error("the answer of the server makes no sense")]
    NoSense,
    /// The user has stopped it.
    #[error("it was stopped")]
    Stopped,
    /// A file could not be written or read.
    #[error("it could not be saved: {0}")]
    Disk(#[from] io::Error),
}

impl From<LoadError> for Trouble {
    fn from(error: LoadError) -> Self {
        match error {
            LoadError::NoCurl => Self::NoCurl,
            LoadError::TooLarge => Self::NoSense,
            LoadError::Stopped => Self::Stopped,
            LoadError::NoAnswer(status) => {
                log::info!("curl ended with {status}");
                Self::NoAnswer
            }
            LoadError::Disk(error) => Self::Disk(error),
        }
    }
}

/// A version that can be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Download {
    /// Its number.
    pub version: String,
    address: String,
}

impl Download {
    /// How much is loaded, about.
    pub const ABOUT: ByteSize = ByteSize::new(130_000_000);

    /// Asks which one is the newest. Blocks.
    ///
    /// # Errors
    ///
    /// Fails if the server cannot be reached or understood.
    pub fn newest() -> Result<Self, Trouble> {
        let platform = downloaded().ok_or(Trouble::NoneForThis)?;
        Self::newest_in(LIST, FILES, platform)
    }

    fn newest_in(list: &str, files: &str, platform: &str) -> Result<Self, Trouble> {
        let mut file = tempfile::tempfile()?;
        let limits = Limits {
            most: LONGEST_LIST,
            patience: Patience::Seconds(60),
            redirection: Redirection::AsSafe,
        };
        web::load(list, limits, &file, |_| true)?;
        file.rewind()?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        Self::read(&text, files, platform).ok_or(Trouble::NoSense)
    }

    fn read(list: &str, files: &str, platform: &str) -> Option<Self> {
        let list: Value = serde_json::from_str(list).ok()?;
        let stable = &list["channels"]["Stable"];
        let version = stable["version"].as_str()?;
        let is_number = version.chars().all(|it| it.is_ascii_digit() || it == '.');
        let mut all = stable["downloads"][KIND].as_array()?.iter();
        let ours = all.find(|it| it["platform"] == platform)?;
        let address = ours["url"].as_str()?;
        (is_number && !version.is_empty() && address.starts_with(files)).then(|| Self {
            version: version.to_owned(),
            address: address.to_owned(),
        })
    }

    /// Loads it and puts it in the place of the one before. `goes_on` hears how many bytes
    /// are there, and can end it. Blocks.
    ///
    /// # Errors
    ///
    /// Fails if it cannot be loaded or unpacked. The one before is still there then.
    pub fn install(
        &self,
        locations: &Locations,
        goes_on: impl FnMut(ByteSize) -> bool,
    ) -> Result<(), Trouble> {
        let mut goes_on = goes_on;
        let file = tempfile::tempfile()?;
        let limits = Limits {
            most: LARGEST,
            patience: Patience::WhileItMoves,
            redirection: Redirection::AsSafe,
        };
        web::load(&self.address, limits, &file, |bytes| {
            goes_on(ByteSize::new(bytes))
        })?;
        own_folder::replace(&locations.program(), |folder| {
            unpack(file, folder)?;
            let mut note = File::create_new(folder.join(VERSION))?;
            io::Write::write_all(&mut note, self.version.as_bytes())?;
            Ok(())
        })
    }

    /// Deletes it again. No engine may run meanwhile. Blocks.
    ///
    /// # Errors
    ///
    /// Fails if the system refuses.
    pub fn remove(locations: &Locations) -> io::Result<()> {
        own_folder::remove(&locations.program())
    }
}

/// Everything in it is in one folder, which is left out.
fn unpack(file: File, folder: &Path) -> Result<(), Trouble> {
    let odd = |_| Trouble::NoSense;
    let mut archive = ZipArchive::new(file).map_err(odd)?;
    let mut left = LARGEST;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(odd)?;
        // Refuses names that lead out of the folder.
        let name = entry.enclosed_name().ok_or(Trouble::NoSense)?;
        let name: PathBuf = name.components().skip(1).collect();
        let to = folder.join(&name);
        let around = if entry.is_dir() {
            Some(to.as_path())
        } else {
            to.parent()
        };
        if let Some(Ok(around)) = around.map(AbsPath::parse) {
            own_folder::make(&around)?;
        }
        if entry.is_dir() || name.as_os_str().is_empty() {
            continue;
        }
        left = left.checked_sub(entry.size()).ok_or(Trouble::NoSense)?;
        let runs = entry.unix_mode().is_some_and(|mode| mode & 0o100 != 0);
        let mut written = create(&to, runs)?;
        let size = entry.size();
        io::copy(&mut entry.by_ref().take(size), &mut written)?;
    }
    let is_whole = folder.join(KIND).is_file();
    is_whole.then_some(()).ok_or(Trouble::NoSense)
}

fn create(file: &Path, runs: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, if runs { 0o700 } else { 0o600 });
    #[cfg(not(unix))]
    let _ = runs;
    options.open(file)
}

/// The program, if it was downloaded.
pub(crate) fn program(locations: &Locations) -> Option<PathBuf> {
    version(locations)?;
    Some(join(&locations.program(), KIND).as_path().to_owned())
}

/// Which one was downloaded.
pub(crate) fn version(locations: &Locations) -> Option<String> {
    let note = join(&locations.program(), VERSION);
    std::fs::read_to_string(note.as_path()).ok()
}

#[cfg(test)]
mod tests;
