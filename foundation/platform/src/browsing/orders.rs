//! [`Order`]: what a tab can ask of an engine.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::Site;

/// One tab of an engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TabId(pub u64);

impl TabId {
    /// Those that pages open by themselves count from here, so that both sides can give
    /// numbers without asking.
    pub(super) const BY_PAGES: u64 = 1 << 32;
}

/// Where cookies and the like of a tab go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Session {
    /// They are still there at the next start.
    Kept,
    /// They go with the engine, and are apart from the kept ones.
    Passing,
}

/// How a page is looked at.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    /// In the pixels of the page.
    pub width: u32,
    /// The same.
    pub height: u32,
    /// How many pixels of the screen are one of the page.
    pub scale: f64,
    /// How many pictures the screen shows in a second.
    pub rate: f64,
}

/// What to show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    /// An address of the web.
    Web(String),
    /// A file of this computer, with the files it may use.
    Page(Site),
}

impl Target {
    /// The file, if it is one.
    #[must_use]
    pub fn file(&self) -> Option<PathBuf> {
        match self {
            Self::Web(_) => None,
            Self::Page(site) => site.file(),
        }
    }
}

/// The keys that change what others mean.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each key can be held with any other"
)]
pub struct Held {
    /// Ctrl.
    pub control: bool,
    /// Shift.
    pub shift: bool,
    /// Alt.
    pub alt: bool,
    /// The key with the sign of the system.
    pub meta: bool,
}

/// A button of the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Button {
    /// The usual one.
    Left,
    /// The wheel.
    Middle,
    /// The one for menus.
    Right,
}

/// A key as pages know it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Key {
    /// A letter, a digit, or whatever else a press writes.
    Writes(char),
    /// Any other by its name on the web, such as `Enter` or `ArrowLeft`.
    Named(String),
}

/// What the user says to a question of a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    /// Yes, and the text if one was asked for.
    Yes(String),
    /// No, or the question was closed.
    No,
}

/// What a tab wants. Places are in the pixels of the page, from its top left corner.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Order {
    /// Makes the tab. Has to come first, except for tabs that a page has opened.
    Open {
        /// Where its cookies go.
        session: Session,
        /// Its size.
        view: Viewport,
        /// Whether pages shall be dark if they can.
        dark: bool,
    },
    /// Ends it.
    Close,
    /// Shows something else.
    Visit(Target),
    /// To the page before.
    Back,
    /// To the page after.
    Forward,
    /// Loads it again.
    Reload,
    /// Loads no more.
    Stop,
    /// It has another size now.
    Look(Viewport),
    /// Whether anybody sees it. It draws only then.
    Show(bool),
    /// Whether it has the keys.
    Focus(bool),
    /// Whether pages shall be dark.
    Dark(bool),
    /// The pointer moves.
    Move {
        /// To here.
        at: (f64, f64),
        /// With these keys.
        held: Held,
    },
    /// A button goes down or up.
    Press {
        /// Which.
        button: Button,
        /// Or else up.
        down: bool,
        /// Here.
        at: (f64, f64),
        /// With these keys.
        held: Held,
    },
    /// The wheel or the touchpad scrolls. What is above goes down for more than 0.
    Scroll {
        /// So many pixels.
        by: (f64, f64),
        /// Here.
        at: (f64, f64),
        /// With these keys.
        held: Held,
    },
    /// A key goes down or up.
    Key {
        /// Which.
        key: Key,
        /// Or else up.
        down: bool,
        /// With these.
        held: Held,
    },
    /// What is in the clipboard of the system, for the next paste.
    Clipboard(String),
    /// To [`super::News::Question`].
    Answer(Answer),
    /// To [`super::News::Menu`]: one of its items, or none.
    Pick(Option<u32>),
    /// To [`super::News::FilesWanted`]. None at all means that the user thought better of it.
    Files(#[serde(with = "paths")] Vec<PathBuf>),
    /// Marks a text and goes to it.
    Find {
        /// What to look for. Nothing ends it.
        text: String,
        /// To the one before, not the one after.
        back: bool,
    },
}

/// Paths as plain text, also those that are not.
mod paths {
    use std::path::PathBuf;

    use onyx_core::{percent_decode, percent_encode};
    use serde::{Deserialize as _, Deserializer, Serialize as _, Serializer};

    pub(super) fn serialize<S: Serializer>(paths: &[PathBuf], to: S) -> Result<S::Ok, S::Error> {
        let texts: Vec<_> = paths.iter().map(|path| percent_encode(path)).collect();
        texts.serialize(to)
    }

    pub(super) fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<Vec<PathBuf>, D::Error> {
        let texts = Vec::<String>::deserialize(from)?;
        Ok(texts.iter().filter_map(|it| percent_decode(it)).collect())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt as _;

    use super::*;

    #[test]
    fn files_arrive_whatever_their_names_are() {
        let odd = OsString::from_vec(b"/tmp/\xff\n|.txt".to_vec());
        let order = Order::Files(vec![odd.into(), "/a b".into()]);
        let text = serde_json::to_string(&order).unwrap();
        assert!(!text.contains('\n'));
        assert_eq!(serde_json::from_str::<Order>(&text).unwrap(), order);
    }
}
