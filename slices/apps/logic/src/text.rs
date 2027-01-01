//! Changes the lists in which a desktop keeps its choices.
//!
//! Other programs write them as well. So a list is replaced as a whole or not at all, and
//! never over a change of somebody else.

use onyx_core::AbsPath;
use onyx_fs::{
    ChangeError, ReadFileError, RewriteError, create_folder, read_file, rewrite, write_new,
};

/// A list with everything there is stays far below this.
const MOST: u64 = 4 * 1024 * 1024;

/// Why a list is as it was.
#[derive(Debug, thiserror::Error)]
pub enum TextError {
    /// The list is damaged, and writing it would lose what is in it.
    #[error("The list cannot be read: {0}")]
    Unreadable(String),
    /// The new list could not be written. The old one is still there.
    #[error("The list was not changed: {0}")]
    Unchanged(String),
}

/// The text of a list. `None` if there is none.
pub(crate) fn read_text(list: &AbsPath) -> Result<Option<String>, TextError> {
    match read_file(list, MOST) {
        Ok(content) => decode(content.bytes).map(Some),
        Err(ReadFileError::Failed(ChangeError::Missing)) => Ok(None),
        Err(error) => Err(TextError::Unreadable(error.to_string())),
    }
}

/// Changes the text of a list, which is empty if there is none yet.
pub(crate) fn change_text(
    list: &AbsPath,
    change: impl FnOnce(&str) -> String,
) -> Result<(), TextError> {
    match read_file(list, MOST) {
        Ok(content) => {
            let text = decode(content.bytes)?;
            let new = change(&text);
            if new == text {
                return Ok(());
            }
            let written = rewrite(list, &content.seen, new.as_bytes());
            written.map_err(|error: RewriteError| TextError::Unchanged(error.to_string()))?;
        }
        Err(ReadFileError::Failed(ChangeError::Missing)) => {
            if let Some(folder) = list.parent() {
                // It is there already, or writing says what is wrong.
                let _ = create_folder(&folder);
            }
            let written = write_new(list, change("").as_bytes());
            written.map_err(|error| TextError::Unchanged(error.to_string()))?;
        }
        Err(error) => return Err(TextError::Unreadable(error.to_string())),
    }
    Ok(())
}

fn decode(bytes: Vec<u8>) -> Result<String, TextError> {
    String::from_utf8(bytes).map_err(|error| TextError::Unreadable(error.to_string()))
}
