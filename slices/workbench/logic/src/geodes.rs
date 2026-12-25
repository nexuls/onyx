//! [`Geodes`]: the folders that were opened in Geode, and what was open in each.
//!
//! Geode shows one folder as a workspace, in place of the file explorer. It has
//! panes and tabs of its own, so that those of the explorer are as they were when
//! the user comes back. Several can be open together. A folder that was closed goes
//! on where it ended when it is opened again.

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
    /// Which part of the sidebar is in front.
    pub side: SidePart,
}

/// The two parts of the sidebar in Geode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidePart {
    /// The folder as a tree.
    #[default]
    Files,
    /// The changes and the history of its repository.
    Git,
}

/// All of them that are remembered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geodes {
    /// Those that are open together, in the order in which they came.
    open: Vec<Geode>,
    /// The one that is on screen, or was before the explorer took its place. Means
    /// nothing while none is open.
    current: usize,
    /// Whether it takes the place of the explorer now.
    shown: bool,
    /// Those that were closed, the last one first.
    left: Vec<Geode>,
}

impl Geode {
    fn new(folder: AbsPath) -> Self {
        Self {
            tabs: Workspace::new(TabContent::Start(folder.clone())),
            folder,
            unfolded: Vec::new(),
            side: SidePart::Files,
        }
    }

    fn to_json(&self) -> Value {
        let unfolded = self.unfolded.iter().map(path_to_text);
        json!({
            "side": match self.side {
                SidePart::Files => "files",
                SidePart::Git => "git",
            },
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
        let side = match json.get("side").map(Value::as_str) {
            // Written before there was git.
            None | Some(Some("files")) => SidePart::Files,
            Some(Some("git")) => SidePart::Git,
            Some(_) => {
                *understood = false;
                SidePart::Files
            }
        };
        Some(Self {
            side,
            unfolded: unfolded.collect(),
            tabs: read(&json["panes"], understood).unwrap_or(new.tabs),
            folder: new.folder,
        })
    }
}

impl Geodes {
    /// Those that are open together.
    #[must_use]
    pub fn open(&self) -> &[Geode] {
        &self.open
    }

    /// The one that takes the place of the explorer, if one does.
    #[must_use]
    pub fn shown(&self) -> Option<&Geode> {
        self.last().filter(|_| self.shown)
    }

    /// The one that was on screen last, also while the explorer is there.
    #[must_use]
    pub fn last(&self) -> Option<&Geode> {
        self.open.get(self.current)
    }

    /// Those that were closed, the last one first.
    #[must_use]
    pub fn left(&self) -> &[Geode] {
        &self.left
    }

    /// The neighbour of the one on screen. After the last comes the first.
    #[must_use]
    pub fn beside(&self, forward: bool) -> Option<&Geode> {
        let count = self.open.len();
        let step = if forward { 1 } else { count.checked_sub(1)? };
        self.open.get((self.current + step).checked_rem(count)?)
    }

    /// An open one, to note what changed in it.
    pub fn open_mut(&mut self, folder: &AbsPath) -> Option<&mut Geode> {
        self.open.iter_mut().find(|geode| geode.folder == *folder)
    }

    /// Brings a folder on screen: the open one, or else as it was left, or for the
    /// first time.
    pub fn enter(&mut self, folder: &AbsPath) -> &Geode {
        let open = self.open.iter().position(|geode| geode.folder == *folder);
        self.current = open.unwrap_or_else(|| {
            let known = self.left.iter().position(|geode| geode.folder == *folder);
            let geode = match known {
                Some(at) => self.left.remove(at),
                None => Geode::new(folder.clone()),
            };
            self.open.push(geode);
            self.open.len() - 1
        });
        self.shown = true;
        &self.open[self.current]
    }

    /// Goes back to the explorer. All of them stay open.
    pub const fn hide(&mut self) {
        self.shown = false;
    }

    /// Closes one, but remembers it. If it was on screen, its neighbour takes its
    /// place, or the explorer after the last one.
    pub fn close(&mut self, folder: &AbsPath) {
        let Some(at) = self.open.iter().position(|geode| geode.folder == *folder) else {
            return;
        };
        self.left.insert(0, self.open.remove(at));
        self.left.truncate(MOST);
        if at < self.current {
            self.current -= 1;
        }
        self.current = self.current.min(self.open.len().saturating_sub(1));
        self.shown &= !self.open.is_empty();
    }

    pub(crate) fn write_to(&self, json: &mut Value) {
        let list = |geodes: &[Geode]| geodes.iter().map(Geode::to_json).collect::<Value>();
        if !self.open.is_empty() {
            json["geode"] = json!({
                "open": list(&self.open),
                "current": self.current,
                "shown": self.shown,
            });
        }
        if !self.left.is_empty() {
            json["geodes"] = list(&self.left);
        }
    }

    pub(crate) fn from_json(open: &Value, left: &Value, understood: &mut bool) -> Self {
        let mut list = |json: &Value| -> Vec<Geode> {
            let listed = json.as_array().into_iter().flatten();
            let geodes = listed.filter_map(|geode| Geode::from_json(geode, understood));
            geodes.collect()
        };
        let (mut left, listed) = (list(left), list(&open["open"]));
        left.truncate(MOST);
        let current = open["current"].as_u64();
        let current = current.and_then(|current| usize::try_from(current).ok());
        Self {
            current: current.unwrap_or(0).min(listed.len().saturating_sub(1)),
            shown: open["shown"] == true && !listed.is_empty(),
            open: listed,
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
        let first = geodes.enter(&path("a")).clone();
        assert_eq!(
            *first.tabs.focused().tabs.current(),
            TabContent::Start(path("a"))
        );
        let open = geodes.open_mut(&path("a")).unwrap();
        open.tabs
            .focused_mut()
            .tabs
            .open(TabContent::File(path("a/b")));
        open.unfolded.push(path("a/c"));
        open.side = SidePart::Git;
        let changed = open.clone();
        geodes.enter(&path("other"));
        geodes.close(&path("a"));

        // It also survives until the next start.
        let session = Session {
            geodes,
            ..Session::default()
        };
        let (read, understood) = Session::parse(&session.to_text());
        assert!(understood);
        assert_eq!(read, session);
        let mut geodes = read.geodes;
        assert_eq!(geodes.shown().unwrap().folder, path("other"));
        assert_eq!(*geodes.enter(&path("a")), changed);
        geodes.close(&path("a"));
        for number in 0..MOST {
            let folder = path(&number.to_string());
            geodes.enter(&folder);
            geodes.close(&folder);
        }
        assert_eq!(*geodes.enter(&path("a")), first, "forgotten");
    }

    #[test]
    fn several_are_open_and_the_neighbour_follows() {
        let mut geodes = Geodes::default();
        assert_eq!(geodes.beside(true), None);
        for name in ["a", "b", "c"] {
            geodes.enter(&path(name));
        }
        let shown = |geodes: &Geodes| geodes.shown().map(|geode| geode.folder.clone());
        let beside = |geodes: &Geodes, forward| geodes.beside(forward).unwrap().folder.clone();
        assert_eq!(beside(&geodes, true), path("a"));
        assert_eq!(beside(&geodes, false), path("b"));
        geodes.enter(&path("b"));
        assert_eq!(geodes.open().len(), 3);
        geodes.close(&path("a"));
        assert_eq!(shown(&geodes), Some(path("b")));
        geodes.close(&path("b"));
        assert_eq!(shown(&geodes), Some(path("c")));
        geodes.hide();
        assert_eq!(shown(&geodes), None);
        assert_eq!(geodes.last().unwrap().folder, path("c"));
        geodes.enter(&path("c"));
        geodes.close(&path("c"));
        assert_eq!((shown(&geodes), geodes.last()), (None, None));
    }

    #[test]
    fn what_makes_no_sense_is_left_out() {
        let text = json!({
            "version": 1,
            "geode": { "open": [{ "folder": 1 }], "current": 7, "shown": true },
            "geodes": [{ "folder": "not a path" }, { "folder": path_to_text(&path("a")) }],
        });
        let (session, understood) = Session::parse(&text.to_string());
        assert!(!understood);
        assert_eq!(session.geodes.shown(), None);
        assert_eq!(session.geodes.left(), [Geode::new(path("a"))]);
    }
}
