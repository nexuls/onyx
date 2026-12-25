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
    /// A shell that starts in a folder.
    Terminal(AbsPath),
    /// What Geode shows of a folder before anything is open in it.
    Start(AbsPath),
}

const FILE: &str = "file";
const TERMINAL: &str = "terminal";
const START: &str = "start";

impl TabContent {
    /// The folder this is about: itself, the one a file is in, or the one a
    /// shell starts in.
    #[must_use]
    pub fn folder(&self) -> AbsPath {
        match self {
            Self::Folder(path) | Self::Terminal(path) | Self::Start(path) => path.clone(),
            // Only the root of a drive has none, and that is no file.
            Self::File(path) => path.parent().unwrap_or_else(|| path.clone()),
        }
    }

    /// For the session file. A folder is only its path, as in the files from
    /// before there was anything else.
    pub(crate) fn to_json(&self) -> Value {
        match self {
            Self::Folder(path) => path_to_text(path).into(),
            Self::File(path) => json!({ FILE: path_to_text(path) }),
            Self::Terminal(path) => json!({ TERMINAL: path_to_text(path) }),
            Self::Start(path) => json!({ START: path_to_text(path) }),
        }
    }

    pub(crate) fn from_json(json: &Value) -> Option<Self> {
        let path = |json: &Value| json.as_str().and_then(path_from_text);
        path(json)
            .map(Self::Folder)
            .or_else(|| path(json.get(FILE)?).map(Self::File))
            .or_else(|| path(json.get(TERMINAL)?).map(Self::Terminal))
            .or_else(|| path(json.get(START)?).map(Self::Start))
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
            TabContent::Terminal(path.clone()),
            TabContent::Start(path),
        ] {
            let json = content.to_json();
            assert_eq!(TabContent::from_json(&json), Some(content));
        }
        for wrong in [json!("docs"), json!({ "file": 1 }), json!({ "new": "/" })] {
            assert_eq!(TabContent::from_json(&wrong), None, "{wrong}");
        }
    }
}
