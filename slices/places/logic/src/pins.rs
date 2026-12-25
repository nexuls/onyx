//! [`Pins`]: folders that the user wants to have at hand, in their own order.

use onyx_core::AbsPath;
use onyx_fs::{Stored, path_from_text, path_to_text};
use serde_json::{Value, json};

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;

/// The pinned folders. None is there twice. One may not exist at the moment,
/// because its drive is unplugged.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pins(Vec<AbsPath>);

impl Pins {
    /// The folders in their order.
    pub fn iter(&self) -> impl Iterator<Item = &AbsPath> {
        self.0.iter()
    }

    /// Whether a folder is pinned.
    #[must_use]
    pub fn contains(&self, folder: &AbsPath) -> bool {
        self.0.contains(folder)
    }

    /// Pins a folder at the end, or takes it away if it is pinned.
    pub fn toggle(&mut self, folder: &AbsPath) {
        if self.contains(folder) {
            self.0.retain(|pinned| pinned != folder);
        } else {
            self.0.push(folder.clone());
        }
    }

    /// Moves a pinned folder to the place of another one. Returns whether that
    /// changed anything.
    pub fn move_to(&mut self, folder: &AbsPath, target: &AbsPath) -> bool {
        let position = |wanted| self.0.iter().position(|pinned| pinned == wanted);
        let (Some(from), Some(to)) = (position(folder), position(target)) else {
            return false;
        };
        let folder = self.0.remove(from);
        self.0.insert(to, folder);
        from != to
    }

    /// Moves a pinned folder up or down, at most to either end. Returns whether
    /// that changed anything.
    pub fn shift(&mut self, folder: &AbsPath, by: isize) -> bool {
        let from = self.0.iter().position(|pinned| pinned == folder);
        let target = from.and_then(|from| self.0.get(from.checked_add_signed(by)?));
        target
            .cloned()
            .is_some_and(|target| self.move_to(folder, &target))
    }
}

impl Stored for Pins {
    const FILE_NAME: &'static str = "places.json";
    const TITLE: &'static str = "The pinned folders";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let mut understood = json["version"] == VERSION;
        let mut pins = Self::default();
        let listed = json["pinned"].as_array();
        understood &= listed.is_some();
        for folder in listed.into_iter().flatten() {
            match folder.as_str().and_then(path_from_text) {
                Some(folder) if !pins.contains(&folder) => pins.0.push(folder),
                Some(_) => {}
                None => understood = false,
            }
        }
        (pins, understood)
    }

    fn to_text(&self) -> String {
        let folders: Vec<_> = self.iter().map(path_to_text).collect();
        format!("{:#}\n", json!({ "version": VERSION, "pinned": folders }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(name: &str) -> AbsPath {
        AbsPath::parse(std::env::temp_dir().join(name)).unwrap()
    }

    fn pins(names: &[&str]) -> Pins {
        let mut pins = Pins::default();
        for name in names {
            pins.toggle(&path(name));
        }
        pins
    }

    #[test]
    fn a_folder_is_pinned_once() {
        assert_eq!(pins(&["a", "b", "a"]), pins(&["b"]));
    }

    #[test]
    fn pins_move_both_ways() {
        let mut moved = pins(&["a", "b", "c"]);
        assert!(moved.move_to(&path("a"), &path("c")));
        assert_eq!(moved, pins(&["b", "c", "a"]));
        assert!(moved.shift(&path("a"), -1));
        assert_eq!(moved, pins(&["b", "a", "c"]));
        assert!(!moved.shift(&path("c"), 1) && !moved.shift(&path("b"), -1));
        assert!(!moved.move_to(&path("gone"), &path("a")));
        assert_eq!(moved, pins(&["b", "a", "c"]));
    }

    #[test]
    fn the_file_is_read_as_it_was_written() {
        let pinned = pins(&["b", "a b"]);
        assert_eq!(Pins::parse(&pinned.to_text()), (pinned, true));
        // One bad line does not lose the others.
        let mut json: Value = serde_json::from_str(&pins(&["a"]).to_text()).unwrap();
        json["pinned"]
            .as_array_mut()
            .unwrap()
            .push(json!("no path"));
        assert_eq!(Pins::parse(&json.to_string()), (pins(&["a"]), false));
        assert_eq!(Pins::parse("{"), (Pins::default(), false));
    }
}
