//! [`FolderViews`]: how single folders are shown, for users who want each to keep its own way.

use onyx_core::AbsPath;
use onyx_fs::{Field, Stored, path_from_text, path_to_text};
use serde_json::{Value, json};

use crate::ViewSettings;

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;
/// So many folders are kept. Nobody misses those that were changed long ago.
const MOST: usize = 500;

/// The folders whose view was changed, the last one at the end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderViews(Vec<(AbsPath, ViewSettings)>);

impl FolderViews {
    /// How a folder was shown, if it had its own way.
    #[must_use]
    pub fn get(&self, folder: &AbsPath) -> Option<ViewSettings> {
        let known = self.0.iter().find(|(known, _)| known == folder);
        known.map(|(_, view)| *view)
    }

    /// Keeps how a folder is shown.
    pub fn set(&mut self, folder: AbsPath, view: ViewSettings) {
        self.0.retain(|(known, _)| *known != folder);
        self.0.push((folder, view));
        let old = self.0.len().saturating_sub(MOST);
        self.0.drain(..old);
    }

    /// Whether no folder has its own way.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Stored for FolderViews {
    const FILE_NAME: &'static str = "folder-views.json";
    const TITLE: &'static str = "The views of single folders";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let list = json["folders"].as_array().map_or(&[][..], Vec::as_slice);
        let read = |entry: &Value| {
            let folder = path_from_text(entry["path"].as_str()?)?;
            Some((folder, ViewSettings::read(&entry["view"])?))
        };
        let views: Vec<_> = list.iter().filter_map(read).collect();
        let understood = json["version"] == VERSION && views.len() == list.len();
        (Self(views), understood)
    }

    fn to_text(&self) -> String {
        let entry = |(folder, view): &(AbsPath, ViewSettings)| json!({ "path": path_to_text(folder), "view": view.write() });
        let folders: Vec<_> = self.0.iter().map(entry).collect();
        format!("{:#}\n", json!({ "version": VERSION, "folders": folders }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Layout;

    fn folder(number: usize) -> AbsPath {
        AbsPath::parse(std::env::temp_dir().join(number.to_string())).unwrap()
    }

    #[test]
    fn views_come_back_and_old_ones_go() {
        let grid = ViewSettings {
            layout: Layout::Grid,
            ..ViewSettings::default()
        };
        let mut views = FolderViews::default();
        for number in 0..MOST {
            views.set(folder(number), ViewSettings::default());
        }
        // Changed again, so it is a new one.
        views.set(folder(0), grid);
        views.set(folder(MOST), grid);
        let (views, understood) = FolderViews::parse(&views.to_text());
        assert!(understood);
        assert_eq!(views.get(&folder(0)), Some(grid));
        assert_eq!(views.get(&folder(1)), None);
        assert_eq!(views.0.len(), MOST);
    }

    #[test]
    fn a_bad_entry_does_not_lose_the_others() {
        let mut views = FolderViews::default();
        views.set(folder(1), ViewSettings::default());
        let text = views.to_text().replacen('[', r#"[{"path": 3}, "#, 1);
        assert_eq!(FolderViews::parse(&text), (views, false));
        assert_eq!(FolderViews::parse(""), (FolderViews::default(), false));
    }
}
