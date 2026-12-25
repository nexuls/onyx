//! [`Geodes`]: the folders that were opened in Geode, and what was open in each.
//!
//! Geode shows one folder as a workspace, in place of the file explorer. It has
//! panes and tabs of its own, so that those of the explorer are as they were when
//! the user comes back. The next visit to the same folder goes on where the last
//! one ended.

use onyx_core::AbsPath;
use onyx_fs::{path_from_text, path_to_text};
use serde_json::{Value, json};

use crate::session::{read, write};
use crate::{TabContent, Workspace};

/// So many folders are remembered after they were left.
const MOST: usize = 12;

/// A folder that was opened in Geode.
#[derive(Clone, Debug, PartialEq)]
pub struct Geode {
    /// The folder.
    pub folder: AbsPath,
    /// What is open.
    pub tabs: Workspace<TabContent>,
    /// The folders that are unfolded in its tree.
    pub unfolded: Vec<AbsPath>,
}

/// All of them that are remembered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geodes {
    /// The one that takes the place of the explorer now.
    open: Option<Geode>,
    /// Those that were left, the last one first.
    left: Vec<Geode>,
}

impl Geode {
    fn new(folder: AbsPath) -> Self {
        Self {
            tabs: Workspace::new(TabContent::Start(folder.clone())),
            folder,
            unfolded: Vec::new(),
        }
    }

    fn to_json(&self) -> Value {
        let unfolded = self.unfolded.iter().map(path_to_text);
        json!({
            "folder": path_to_text(&self.folder),
            "panes": write(&self.tabs),
            "unfolded": unfolded.collect::<Vec<_>>(),
        })
    }

    fn from_json(json: &Value, understood: &mut bool) -> Option<Self> {
        let folder = json["folder"].as_str().and_then(path_from_text);
        *understood &= folder.is_some();
        let new = Self::new(folder?);
        let unfolded = json["unfolded"].as_array().into_iter().flatten();
        let unfolded = unfolded.filter_map(|path| path_from_text(path.as_str()?));
        Some(Self {
            unfolded: unfolded.collect(),
            tabs: read(&json["panes"], understood).unwrap_or(new.tabs),
            folder: new.folder,
        })
    }
}

impl Geodes {
    /// The folder that is open in Geode, if one is.
    #[must_use]
    pub const fn open(&self) -> Option<&Geode> {
        self.open.as_ref()
    }

    /// The open one, to note what changed in it.
    pub const fn open_mut(&mut self) -> Option<&mut Geode> {
        self.open.as_mut()
    }

    /// Opens a folder as it was left, or for the first time. Another one that is
    /// open is left.
    pub fn enter(&mut self, folder: AbsPath) -> &Geode {
        self.leave();
        let known = self.left.iter().position(|geode| geode.folder == folder);
        let geode = match known {
            Some(at) => self.left.remove(at),
            None => Geode::new(folder),
        };
        self.open.insert(geode)
    }

    /// Goes back to the explorer.
    pub fn leave(&mut self) {
        if let Some(geode) = self.open.take() {
            self.left.insert(0, geode);
            self.left.truncate(MOST);
        }
    }

    pub(crate) fn write_to(&self, json: &mut Value) {
        if let Some(open) = &self.open {
            json["geode"] = open.to_json();
        }
        if !self.left.is_empty() {
            json["geodes"] = self.left.iter().map(Geode::to_json).collect();
        }
    }

    pub(crate) fn from_json(open: &Value, left: &Value, understood: &mut bool) -> Self {
        let open = (!open.is_null()).then(|| Geode::from_json(open, understood));
        let listed = left.as_array().into_iter().flatten();
        let left = listed.filter_map(|geode| Geode::from_json(geode, understood));
        let left = left.take(MOST).collect();
        Self {
            open: open.flatten(),
            left,
        }
    }
}

#[cfg(test)]
mod tests {
    use onyx_fs::Stored as _;

    use super::*;
    use crate::Session;

    fn path(name: &str) -> AbsPath {
        AbsPath::parse(std::env::temp_dir().join(name)).unwrap()
    }

    #[test]
    fn a_folder_is_found_as_it_was_left() {
        let mut geodes = Geodes::default();
        let first = geodes.enter(path("a")).clone();
        assert_eq!(
            *first.tabs.focused().tabs.current(),
            TabContent::Start(path("a"))
        );
        let open = geodes.open_mut().unwrap();
        open.tabs
            .focused_mut()
            .tabs
            .open(TabContent::File(path("a/b")));
        open.unfolded.push(path("a/c"));
        let changed = open.clone();
        geodes.enter(path("other"));

        // It also survives until the next start.
        let session = Session {
            geodes,
            ..Session::default()
        };
        let (read, understood) = Session::parse(&session.to_text());
        assert!(understood);
        assert_eq!(read, session);
        let mut geodes = read.geodes;
        assert_eq!(geodes.open().unwrap().folder, path("other"));
        assert_eq!(*geodes.enter(path("a")), changed);
        geodes.leave();
        assert_eq!(geodes.open(), None);
        for number in 0..MOST {
            geodes.enter(path(&number.to_string()));
        }
        geodes.leave();
        assert_eq!(*geodes.enter(path("a")), first, "forgotten");
    }

    #[test]
    fn what_makes_no_sense_is_left_out() {
        let text = json!({
            "version": 1,
            "geode": { "folder": 1 },
            "geodes": [{ "folder": "not a path" }, { "folder": path_to_text(&path("a")) }],
        });
        let (session, understood) = Session::parse(&text.to_string());
        assert!(!understood);
        assert_eq!(session.geodes.open(), None);
        assert_eq!(session.geodes.left, [Geode::new(path("a"))]);
    }
}
