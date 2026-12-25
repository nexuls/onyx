//! [`Sidebar`]: how wide the sidebar is, and what of it is open.

use onyx_fs::Stored;
use serde_json::{Value, json};

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;

/// The width in pixels, kept while the sidebar is closed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sidebar {
    width: f32,
    open: bool,
    folders_open: bool,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            width: Self::USUAL,
            open: true,
            folders_open: true,
        }
    }
}

impl Sidebar {
    /// Names of places fit well.
    const USUAL: f32 = 240.0;
    /// Narrower, and free space can no longer be read.
    const LEAST: f32 = 180.0;
    const MOST: f32 = 420.0;
    /// Pulled in further than this, the user wants it gone.
    const CLOSES: f32 = 110.0;

    /// The width it has, or would have when opened.
    #[must_use]
    pub const fn width(self) -> f32 {
        self.width
    }

    /// Whether it can be seen.
    #[must_use]
    pub const fn is_open(self) -> bool {
        self.open
    }

    /// Opens or closes it.
    pub const fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Whether the list of open folders in it is unfolded.
    #[must_use]
    pub const fn shows_folders(self) -> bool {
        self.folders_open
    }

    /// Folds the list of open folders, or unfolds it.
    pub const fn toggle_folders(&mut self) {
        self.folders_open = !self.folders_open;
    }

    /// Follows the pointer that drags its edge. Far in, it closes, and it comes
    /// back when the pointer does.
    pub const fn drag_to(&mut self, width: f32) {
        self.open = width >= Self::CLOSES;
        if self.open {
            self.width = width.clamp(Self::LEAST, Self::MOST);
        }
    }

    /// Goes back to the width it had at first.
    pub const fn reset(&mut self) {
        self.width = Self::USUAL;
        self.open = true;
    }
}

impl Stored for Sidebar {
    const FILE_NAME: &'static str = "workbench.json";
    const TITLE: &'static str = "The settings of the window";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let sidebar = &json["sidebar"];
        let (width, open) = (sidebar.get("width"), sidebar.get("open"));
        let known_width = width.map_or(Some(f64::from(Self::USUAL)), Value::as_f64);
        let known_open = open.map_or(Some(true), Value::as_bool);
        let folders = sidebar.get("folders_open");
        let known_folders = folders.map_or(Some(true), Value::as_bool);
        let understood = json["version"] == VERSION
            && known_width.is_some()
            && known_open.is_some()
            && known_folders.is_some();
        #[allow(clippy::cast_possible_truncation, reason = "pixels need no more")]
        let width = known_width.map_or(Self::USUAL, |width| width as f32);
        let sidebar = Self {
            // A width from another version may no longer be allowed.
            width: width.clamp(Self::LEAST, Self::MOST),
            open: known_open.unwrap_or(true),
            folders_open: known_folders.unwrap_or(true),
        };
        (sidebar, understood)
    }

    fn to_text(&self) -> String {
        let json = json!({
            "version": VERSION,
            // Fractions of a pixel mean nothing and are ugly to read.
            "sidebar": {
                "width": self.width.round(),
                "open": self.open,
                "folders_open": self.folders_open,
            },
        });
        format!("{json:#}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_back_as_it_was_but_within_limits() {
        let mut sidebar = Sidebar::default();
        sidebar.drag_to(300.4);
        sidebar.toggle();
        sidebar.toggle_folders();
        let (read, understood) = Sidebar::parse(&sidebar.to_text());
        assert!(understood);
        assert_eq!((read.width(), read.is_open()), (300.0, false));
        assert!(!read.shows_folders());

        let read = |sidebar: &str| Sidebar::parse(&format!(r#"{{"version": 1, {sidebar}}}"#));
        let (wide, understood) = read(r#""sidebar": {"width": 1e99}"#);
        assert_eq!((wide.width(), understood), (Sidebar::MOST, true));
        let (odd, understood) = read(r#""sidebar": {"width": "wide", "open": false}"#);
        assert_eq!((odd.width(), odd.is_open()), (Sidebar::USUAL, false));
        assert!(!understood);
        assert!(!Sidebar::parse("{").1);
    }

    #[test]
    fn dragging_stays_within_limits_and_closes_far_in() {
        let mut sidebar = Sidebar::default();
        sidebar.drag_to(9000.0);
        assert_eq!(sidebar.width(), Sidebar::MOST);
        sidebar.drag_to(150.0);
        assert_eq!((sidebar.width(), sidebar.is_open()), (Sidebar::LEAST, true));
        sidebar.drag_to(300.0);
        sidebar.drag_to(40.0);
        assert!(!sidebar.is_open());
        sidebar.toggle();
        assert_eq!((sidebar.width(), sidebar.is_open()), (300.0, true));
    }
}
