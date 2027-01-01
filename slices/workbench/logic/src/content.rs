//! [`TabContent`]: what a tab shows, as far as it has to be known to bring the
//! tab back.
//!
//! This slice only remembers it. The app knows the views that belong to it.

use onyx_core::AbsPath;
use onyx_fs::{path_from_text, path_to_text};
use serde_json::{Value, json};

/// What to open in a tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabContent {
    /// The files in a folder.
    Folder(AbsPath),
    /// The text of a file.
    File(AbsPath),
    /// A file that is only looked at, such as a picture.
    Viewed(AbsPath),
    /// A film or a song.
    Played(AbsPath),
    /// What is in an archive.
    Archive(AbsPath),
    /// A file seen as the page that it describes.
    Page(AbsPath),
    /// A page of the web.
    Website {
        /// Where it is. Empty for a tab in which nothing was visited yet.
        address: String,
        /// The folder that the user came from.
        folder: AbsPath,
    },
    /// A shell that starts in a folder.
    Terminal(AbsPath),
    /// What Geode shows of a folder before anything is open in it.
    Start(AbsPath),
    /// The talk of somebody else, opened from a folder. It is over by the next start, so it
    /// never comes back.
    Visit(AbsPath),
    /// The changes and the history of the repository around a folder.
    Repository(AbsPath),
    /// Who wrote the repository around a folder, in what and when.
    Insight(AbsPath),
    /// The disk usage page, opened from a folder. It starts with the drives again, since to
    /// analyse one takes a while.
    Usage(AbsPath),
    /// What is not committed in the repository with this top folder.
    Changes(AbsPath),
    /// What is not committed in one file, or in the files of one folder.
    Change {
        /// The top folder of its repository.
        repository: AbsPath,
        /// Where it is. It may be gone, if that is the change.
        file: AbsPath,
    },
    /// The commits that changed a file.
    FileHistory(AbsPath),
    /// The commits that changed something in a folder.
    FolderHistory(AbsPath),
    /// What a commit changed.
    Commit {
        /// The top folder of its repository.
        repository: AbsPath,
        /// Its number, as git writes it. Whoever opens it has to understand it.
        id: String,
    },
}

const FILE: &str = "file";
const VIEWED: &str = "viewed";
const PLAYED: &str = "played";
const ARCHIVE: &str = "archive";
const PAGE: &str = "page";
const WEBSITE: &str = "website";
const FOLDER: &str = "folder";
const TERMINAL: &str = "terminal";
const START: &str = "start";
const REPOSITORY: &str = "repository";
const INSIGHT: &str = "insight";
const USAGE: &str = "usage";
const CHANGES: &str = "changes";
const CHANGE: &str = "change";
const COMMIT: &str = "commit";
const FILE_HISTORY: &str = "file_history";
const FOLDER_HISTORY: &str = "folder_history";

impl TabContent {
    /// The folder this is about: itself, the one a file is in, or the one a
    /// shell starts in.
    #[must_use]
    pub fn folder(&self) -> AbsPath {
        match self {
            Self::Folder(path)
            | Self::Terminal(path)
            | Self::Start(path)
            | Self::Visit(path)
            | Self::Repository(path)
            | Self::Insight(path)
            | Self::Usage(path)
            | Self::Changes(path)
            | Self::FolderHistory(path)
            | Self::Website { folder: path, .. }
            | Self::Change {
                repository: path, ..
            }
            | Self::Commit {
                repository: path, ..
            } => path.clone(),
            // Only the root of a drive has none, and that is no file.
            Self::File(path)
            | Self::Viewed(path)
            | Self::Played(path)
            | Self::Archive(path)
            | Self::Page(path)
            | Self::FileHistory(path) => path.parent().unwrap_or_else(|| path.clone()),
        }
    }

    /// Whether the next start brings it back.
    pub(crate) const fn lasts(&self) -> bool {
        !matches!(self, Self::Visit(_))
    }

    /// For the session file. A folder is only its path, as in the files from
    /// before there was anything else. It also stands for what does not last.
    pub(crate) fn to_json(&self) -> Value {
        match self {
            Self::Folder(path) | Self::Visit(path) => path_to_text(path).into(),
            Self::File(path) => json!({ FILE: path_to_text(path) }),
            Self::Viewed(path) => json!({ VIEWED: path_to_text(path) }),
            Self::Played(path) => json!({ PLAYED: path_to_text(path) }),
            Self::Archive(path) => json!({ ARCHIVE: path_to_text(path) }),
            Self::Page(path) => json!({ PAGE: path_to_text(path) }),
            Self::Website { address, folder } => {
                json!({ WEBSITE: address, FOLDER: path_to_text(folder) })
            }
            Self::Terminal(path) => json!({ TERMINAL: path_to_text(path) }),
            Self::Start(path) => json!({ START: path_to_text(path) }),
            Self::Repository(path) => json!({ REPOSITORY: path_to_text(path) }),
            Self::Insight(path) => json!({ INSIGHT: path_to_text(path) }),
            Self::Usage(path) => json!({ USAGE: path_to_text(path) }),
            Self::Changes(path) => json!({ CHANGES: path_to_text(path) }),
            Self::FileHistory(path) => json!({ FILE_HISTORY: path_to_text(path) }),
            Self::FolderHistory(path) => json!({ FOLDER_HISTORY: path_to_text(path) }),
            Self::Change { repository, file } => {
                json!({ CHANGE: path_to_text(file), REPOSITORY: path_to_text(repository) })
            }
            Self::Commit { repository, id } => {
                json!({ COMMIT: id, REPOSITORY: path_to_text(repository) })
            }
        }
    }

    pub(crate) fn from_json(json: &Value) -> Option<Self> {
        let path = |json: &Value| json.as_str().and_then(path_from_text);
        // These have two entries, one of which is also a kind of its own.
        if let Some(file) = json.get(CHANGE) {
            return Some(Self::Change {
                repository: path(json.get(REPOSITORY)?)?,
                file: path(file)?,
            });
        }
        if let Some(id) = json.get(COMMIT) {
            return Some(Self::Commit {
                repository: path(json.get(REPOSITORY)?)?,
                id: id.as_str()?.to_owned(),
            });
        }
        if let Some(address) = json.get(WEBSITE) {
            return Some(Self::Website {
                address: address.as_str()?.to_owned(),
                folder: path(json.get(FOLDER)?)?,
            });
        }
        path(json)
            .map(Self::Folder)
            .or_else(|| path(json.get(FILE)?).map(Self::File))
            .or_else(|| path(json.get(VIEWED)?).map(Self::Viewed))
            .or_else(|| path(json.get(PLAYED)?).map(Self::Played))
            .or_else(|| path(json.get(ARCHIVE)?).map(Self::Archive))
            .or_else(|| path(json.get(PAGE)?).map(Self::Page))
            .or_else(|| path(json.get(TERMINAL)?).map(Self::Terminal))
            .or_else(|| path(json.get(START)?).map(Self::Start))
            .or_else(|| path(json.get(REPOSITORY)?).map(Self::Repository))
            .or_else(|| path(json.get(INSIGHT)?).map(Self::Insight))
            .or_else(|| path(json.get(USAGE)?).map(Self::Usage))
            .or_else(|| path(json.get(CHANGES)?).map(Self::Changes))
            .or_else(|| path(json.get(FILE_HISTORY)?).map(Self::FileHistory))
            .or_else(|| path(json.get(FOLDER_HISTORY)?).map(Self::FolderHistory))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_comes_back() {
        let path = AbsPath::parse(std::env::temp_dir()).unwrap();
        for content in [
            TabContent::Folder(path.clone()),
            TabContent::File(path.clone()),
            TabContent::Viewed(path.clone()),
            TabContent::Played(path.clone()),
            TabContent::Archive(path.clone()),
            TabContent::Page(path.clone()),
            TabContent::Website {
                address: "https://example.com/a?b".into(),
                folder: path.clone(),
            },
            TabContent::Terminal(path.clone()),
            TabContent::Start(path.clone()),
            TabContent::Repository(path.clone()),
            TabContent::Insight(path.clone()),
            TabContent::Usage(path.clone()),
            TabContent::Changes(path.clone()),
            TabContent::FileHistory(path.clone()),
            TabContent::FolderHistory(path.clone()),
            TabContent::Change {
                repository: path.clone(),
                file: path.clone(),
            },
            TabContent::Commit {
                repository: path,
                id: "1a2b".into(),
            },
        ] {
            let json = content.to_json();
            assert_eq!(TabContent::from_json(&json), Some(content));
        }
        for wrong in [
            json!("docs"),
            json!({ "file": 1 }),
            json!({ "new": "/" }),
            json!({ "commit": "1a2b" }),
            json!({ "change": "/" }),
            json!({ "website": "https://example.com" }),
        ] {
            assert_eq!(TabContent::from_json(&wrong), None, "{wrong}");
        }
    }
}
