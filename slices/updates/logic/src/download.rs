//! [`Download`]: a new version that was loaded and waits to take the place of this one.

use std::fs::File;
use std::io::{self, Read as _};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use onyx_core::AbsPath;
use onyx_fs::{own_file, own_program};
use sha2::{Digest as _, Sha256};
use tempfile::TempDir;

use crate::{Installed, Trouble};

/// How the folders of downloads begin.
const PREFIX: &str = "onyx-update-";
/// A folder with nothing new for so long belongs to nobody any more. The installer needs its
/// own only for a moment.
const FORGOTTEN: Duration = Duration::from_hours(24);

/// The file of a new version. It is gone when this is dropped.
#[derive(Debug)]
pub struct Download {
    installed: Installed,
    file: PathBuf,
    sum: [u8; 32],
    /// Only this user can look into it.
    #[allow(dead_code, reason = "kept because dropping it removes the file")]
    folder: TempDir,
}

/// What has to happen after Onyx has ended.
#[derive(Clone, Debug)]
pub enum Restart {
    /// The new version is in place and has to be started.
    Start(AbsPath),
    /// The installer replaces Onyx, and starts it.
    Install(Arc<Download>),
}

impl Download {
    /// Makes room, and finds out early whether this copy could be replaced at all.
    pub(crate) fn prepare(name: &str, installed: &Installed) -> Result<Self, Trouble> {
        own_file::sweep_temporary(&std::env::temp_dir(), PREFIX, FORGOTTEN);
        if let Installed::AppImage(image) = installed {
            own_program::can_replace(image).map_err(Trouble::NoAccess)?;
        }
        let folder = tempfile::Builder::new().prefix(PREFIX).tempdir()?;
        Ok(Self {
            installed: installed.clone(),
            file: folder.path().join(name),
            sum: [0; 32],
            folder,
        })
    }

    /// Says what the file has to be.
    pub(crate) const fn expect(&mut self, sum: [u8; 32]) {
        self.sum = sum;
    }

    pub(crate) fn create(&self) -> io::Result<File> {
        File::create_new(&self.file)
    }

    /// Whether the file is what was signed.
    pub(crate) fn check(&self) -> Result<(), Trouble> {
        let mut sum = Sha256::new();
        let mut file = File::open(&self.file)?;
        let mut piece = vec![0; 1 << 16];
        loop {
            match file.read(&mut piece)? {
                0 => break,
                length => sum.update(&piece[..length]),
            }
        }
        if sum.finalize()[..] == self.sum {
            Ok(())
        } else {
            Err(Trouble::NotSigned)
        }
    }

    /// Puts it in place as far as that is possible while Onyx runs, and tells what is left
    /// to do. Blocks.
    ///
    /// # Errors
    ///
    /// Fails if the file was changed since it was loaded, or if this copy cannot be
    /// replaced. The old version is then still there.
    pub fn install(self: &Arc<Self>) -> Result<Restart, Trouble> {
        // It may have waited for hours.
        self.check()?;
        match &self.installed {
            Installed::AppImage(image) => {
                own_program::replace(image, &self.file).map_err(Trouble::NoAccess)?;
                Ok(Restart::Start(image.clone()))
            }
            Installed::Setup => Ok(Restart::Install(Arc::clone(self))),
            Installed::Otherwise => Err(Trouble::NoAccess(io::ErrorKind::Unsupported.into())),
        }
    }
}

impl Restart {
    /// Starts what comes next. To be called when nothing is left to be saved, because the
    /// installer ends whatever still runs.
    ///
    /// # Errors
    ///
    /// Fails if the program cannot be started.
    pub fn start(self) -> io::Result<()> {
        match self {
            Self::Start(program) => onyx_platform::start_program(program.as_path(), &[]),
            Self::Install(download) => {
                let started = onyx_platform::start_program(&download.file, &INSTALLER);
                if started.is_ok() {
                    // It needs its file longer than we live. A later download removes it.
                    std::mem::forget(download);
                }
                started
            }
        }
    }
}

/// Without a question, and `onyx.iss` knows the last one.
const INSTALLER: [&str; 4] = [
    "/VERYSILENT",
    "/SUPPRESSMSGBOXES",
    "/NORESTART",
    "/STARTONYX=yes",
];

#[cfg(test)]
impl Download {
    pub(crate) fn folder(&self) -> &std::path::Path {
        self.folder.path()
    }
}
