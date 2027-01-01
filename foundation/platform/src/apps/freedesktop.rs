//! The apps of Linux desktops.
//!
//! Apps describe themselves in desktop entries, and `mimeapps.list` says which of
//! them the user prefers. Everything is read again each time, because apps come
//! and go while Onyx runs, and it takes only a few milliseconds.

use std::io::ErrorKind;
use std::process::Command;

use onyx_core::{AbsPath, NonEmpty};

use super::{App, AppError, AppService, Offer};
use crate::default_app::Desktop;
use crate::folders::{below, config_folder};
use crate::launch::launch;
use crate::terminal::run_in_terminal;
use crate::themes::freedesktop::{Folders, Themes};

use self::entry::DesktopEntry;
use self::installed::Installed;
use self::surroundings::Surroundings;

mod associations;
mod command;
mod entry;
mod installed;
mod surroundings;
#[cfg(test)]
mod tests;

/// The installed apps, and what they are for.
pub(super) struct Apps;

impl AppService for Apps {
    fn offer(&self, files: &NonEmpty<AbsPath>) -> Result<Offer, AppError> {
        let icons = Themes::from_env().app_icons();
        let installed = Installed::read(&Folders::from_env(), &Surroundings::from_env());
        Ok(installed.offer(files, &icons))
    }

    fn open(&self, app: &App, files: &NonEmpty<AbsPath>) -> Result<(), AppError> {
        let installed = Installed::read(&Folders::from_env(), &Surroundings::from_env());
        let entry = installed.entries.get(&app.id).ok_or(AppError::Gone)?;
        start(entry, files)
    }

    fn choices(&self) -> Result<AbsPath, AppError> {
        let folder = config_folder().ok_or(AppError::NotOffered)?;
        below(&folder, &["mimeapps.list"]).ok_or(AppError::NotOffered)
    }

    fn desktop(&self) -> Option<Desktop> {
        Desktop::of_session()
    }
}

fn start(entry: &DesktopEntry, files: &NonEmpty<AbsPath>) -> Result<(), AppError> {
    let first = files.first();
    let folder = first.parent().unwrap_or_else(|| first.clone());
    let wanted = entry.folder.as_ref();
    let folder = wanted
        .and_then(|folder| AbsPath::parse(folder).ok())
        .unwrap_or(folder);
    for words in entry.command.with(files, &entry.title) {
        if entry.in_terminal {
            run_in_terminal(&words, &folder)?;
            continue;
        }
        let Some((program, arguments)) = words.split_first() else {
            return Err(AppError::Gone);
        };
        let mut command = Command::new(program);
        command.args(arguments).current_dir(folder.as_path());
        launch(command).map_err(|error| {
            if error.kind() == ErrorKind::NotFound {
                AppError::Gone
            } else {
                error.into()
            }
        })?;
    }
    Ok(())
}
