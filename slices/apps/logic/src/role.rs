//! Makes Onyx the file manager of the desktop, or the one that asks for files (APP-09).
//!
//! Files that belong to Onyx as a whole are replaced and removed, and carry a mark that says
//! so. In the lists of the desktop only the words about Onyx change.

use onyx_core::AbsPath;
use onyx_fs::own_file;
use onyx_platform::apps::{is_usual, with_usual, without_usual};
use onyx_platform::default_app::{
    Desktop, ENTRY, ICON_MARK, KINDS, MARK, OwnFile, Preferred, Role, with_dialogs, without_dialogs,
};

use crate::text::{TextError, change_text, read_text};

/// Why Onyx did not get a role, or kept it.
#[derive(Debug, thiserror::Error)]
pub enum RoleError {
    /// The desktop says too little about itself, or the path of Onyx has a letter that its
    /// files cannot hold.
    #[error("This desktop cannot be told where Onyx is")]
    NoDesktop,
    /// Somebody else has put a file there.
    #[error("{0} is not from Onyx, so it was not replaced")]
    Taken(String),
    /// A file of Onyx could not be changed.
    #[error("{file} could not be changed: {error}")]
    Own {
        /// Which one.
        file: String,
        /// What the system says.
        error: std::io::Error,
    },
    /// A list of the desktop could not be changed.
    #[error("The settings of the desktop were not changed: {0}")]
    Settings(#[from] TextError),
}

/// Whether the desktop uses this Onyx. Blocks.
#[must_use]
pub fn has_role(desktop: &Desktop, role: Role) -> bool {
    let reads = |path: &AbsPath| read_text(path).ok().flatten();
    let is_chosen = match role {
        Role::FileManager => desktop
            .choices()
            .and_then(|list| reads(&list))
            .is_some_and(|text| KINDS.iter().all(|kind| is_usual(&text, kind, ENTRY))),
        Role::FileDialogs => match desktop.preferred() {
            Some(Preferred::Users(own)) => {
                reads(&own).is_some_and(|text| with_dialogs(&text) == text)
            }
            Some(Preferred::Systems { .. }) | None => false,
        },
    };
    // Whose icon it is does not matter, but without any the desktop shows a stand-in.
    let has_icon = icon(desktop, role).is_none_or(|icon| icon.path.as_path().exists());
    // Those of an Onyx that lies somewhere else say another path.
    let own = desktop.files(role).unwrap_or_default();
    is_chosen
        && has_icon
        && !own.is_empty()
        && own
            .iter()
            .all(|file| reads(&file.path).as_ref() == Some(&file.text))
}

/// Gives this Onyx the role. Blocks.
///
/// # Errors
///
/// Fails when a file cannot be written, or is not from Onyx.
pub fn take_role(desktop: &Desktop, role: Role) -> Result<(), RoleError> {
    let files = desktop.files(role).ok_or(RoleError::NoDesktop)?;
    for file in &files {
        is_ours(&file.path)?;
    }
    for file in &files {
        own_file::save(&file.path, file.text.as_bytes()).map_err(|error| own(&file.path, error))?;
    }
    if let Some(icon) = icon(desktop, role)
        && is_our_icon(&icon.path) != Some(false)
    {
        own_file::save(&icon.path, icon.text.as_bytes()).map_err(|error| own(&icon.path, error))?;
    }
    // Only now there is something that they can lead to.
    match role {
        Role::FileManager => {
            let list = desktop.choices().ok_or(RoleError::NoDesktop)?;
            change_text(&list, |text| {
                let add = |text: String, kind: &&str| with_usual(&text, kind, ENTRY);
                KINDS.iter().fold(text.to_owned(), add)
            })?;
        }
        Role::FileDialogs => match desktop.preferred().ok_or(RoleError::NoDesktop)? {
            Preferred::Users(list) => change_text(&list, with_dialogs)?,
            Preferred::Systems { new, from } => {
                let text = systems(from.as_ref())?;
                let text = format!("{MARK}\n{}", with_dialogs(&text));
                own_file::save(&new, text.as_bytes()).map_err(|error| own(&new, error))?;
            }
        },
    }
    desktop.tell();
    Ok(())
}

/// Takes the role away, and whoever had it before has it again. Blocks.
///
/// # Errors
///
/// Fails when a file cannot be changed.
pub fn leave_role(desktop: &Desktop, role: Role) -> Result<(), RoleError> {
    match role {
        Role::FileManager => {
            let list = desktop.choices().ok_or(RoleError::NoDesktop)?;
            if read_text(&list)?.is_some() {
                change_text(&list, |text| {
                    let remove = |text: String, kind: &&str| without_usual(&text, kind, ENTRY);
                    KINDS.iter().fold(text.to_owned(), remove)
                })?;
            }
        }
        Role::FileDialogs => {
            if let Some(Preferred::Users(list)) = desktop.preferred() {
                leave_dialogs(desktop, &list)?;
            }
        }
    }
    for file in desktop.files(role).ok_or(RoleError::NoDesktop)? {
        if is_ours(&file.path).is_ok() {
            remove(&file.path)?;
        }
    }
    if let Some(icon) = icon(desktop, role)
        && is_our_icon(&icon.path) == Some(true)
    {
        remove(&icon.path)?;
    }
    desktop.tell();
    Ok(())
}

fn leave_dialogs(desktop: &Desktop, list: &AbsPath) -> Result<(), RoleError> {
    let text = read_text(list)?.unwrap_or_default();
    let without = |text: &str| {
        let text = text.strip_prefix(MARK).map_or(text, str::trim_start);
        without_dialogs(text)
    };
    // It began as a copy of this. Without it, the updates of the system count again.
    let systems = systems(desktop.systems_preferred().as_ref())?;
    if text.starts_with(MARK) && without(&text) == without_dialogs(&systems) {
        return remove(list);
    }
    Ok(change_text(list, without)?)
}

fn systems(from: Option<&AbsPath>) -> Result<String, RoleError> {
    let text = from.map(read_text).transpose()?;
    Ok(text.flatten().unwrap_or_default())
}

/// Whether the file may be replaced or removed. One that is not there may.
fn is_ours(path: &AbsPath) -> Result<(), RoleError> {
    let text = read_text(path)?;
    if text.is_none_or(|text| text.starts_with(MARK)) {
        Ok(())
    } else {
        Err(RoleError::Taken(path.as_path().display().to_string()))
    }
}

/// The icon that this role needs. Dialogs of other programs show none.
fn icon(desktop: &Desktop, role: Role) -> Option<OwnFile> {
    match role {
        Role::FileManager => desktop.icon(),
        Role::FileDialogs => None,
    }
}

/// Whether the icon there was made by [`take_role`]. `None` if there is none. One that
/// cannot be read is from somebody else.
fn is_our_icon(path: &AbsPath) -> Option<bool> {
    match read_text(path) {
        Ok(text) => text.map(|text| text.trim_end().ends_with(ICON_MARK)),
        Err(_) => Some(false),
    }
}

fn remove(path: &AbsPath) -> Result<(), RoleError> {
    own_file::remove(path).map_err(|error| own(path, error))
}

fn own(path: &AbsPath, error: std::io::Error) -> RoleError {
    let file = path.as_path().display().to_string();
    RoleError::Own { file, error }
}

#[cfg(test)]
#[cfg(unix)]
mod tests;
