//! [`News`]: what an engine tells about a tab.

use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::{TabId, Target};

/// What a page looks like now.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    /// In pixels of the screen.
    pub width: u32,
    /// The same.
    pub height: u32,
    /// Blue, green, red and 255 for each of them, row by row without gaps.
    pub pixels: Vec<u8>,
}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Picture({}x{})", self.width, self.height)
    }
}

/// What a question of a page is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// It only tells something.
    Alert,
    /// Yes or no.
    Confirm,
    /// Wants a text.
    Prompt,
    /// Whether to leave a page on which something may be lost.
    Leave,
}

/// A line of a menu that a page opens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuItem {
    /// What it says.
    pub label: String,
    /// Whether it is the one that counts now.
    pub chosen: bool,
    /// Headings and some others cannot be chosen.
    pub available: bool,
}

/// What the pointer shall look like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "they are called as in CSS")]
pub enum Pointing {
    #[default]
    Default,
    Pointer,
    Text,
    Grab,
    Grabbing,
    NotAllowed,
    Crosshair,
    ColumnResize,
    RowResize,
    Hidden,
}

impl Pointing {
    /// From the name in CSS.
    pub(super) fn named(name: &str) -> Self {
        match name {
            "pointer" => Self::Pointer,
            "text" | "vertical-text" => Self::Text,
            "grab" | "all-scroll" | "move" => Self::Grab,
            "grabbing" => Self::Grabbing,
            "not-allowed" | "no-drop" => Self::NotAllowed,
            "crosshair" | "cell" => Self::Crosshair,
            "col-resize" | "ew-resize" | "e-resize" | "w-resize" => Self::ColumnResize,
            "row-resize" | "ns-resize" | "n-resize" | "s-resize" => Self::RowResize,
            "none" => Self::Hidden,
            _ => Self::Default,
        }
    }
}

/// How loading a file for the user goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Saved {
    /// It has begun.
    Began(String),
    /// It is there, under this name.
    Done(PathBuf),
    /// It is there, but not yet under the name that it shall have.
    Unnamed {
        /// Where it is.
        at: PathBuf,
        /// What it wants to be called. This comes from the web, so it may be anything.
        name: String,
    },
    /// Something went wrong.
    Failed(String),
}

/// What happens in a tab.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum News {
    /// It looks like this now.
    #[serde(skip)]
    Drawn(Picture),
    /// The page is called so.
    Title(String),
    /// It is here now.
    At(Target),
    /// Whether it loads, and whether there is a page before and after it.
    Loading {
        /// Or else it is there.
        busy: bool,
        /// Whether [`super::Order::Back`] leads anywhere.
        back: bool,
        /// Whether [`super::Order::Forward`] leads anywhere.
        forward: bool,
    },
    /// The page cannot be shown.
    Failed {
        /// What was wanted.
        address: String,
        /// What is wrong.
        why: String,
    },
    /// The page has broken down. Loading it again starts it anew.
    Crashed,
    /// A page of the user wanted a file that it may not have.
    Kept(String),
    /// The page wants to show something in another tab.
    TabWanted(String),
    /// The page has opened another tab, which is there already.
    TabCame(TabId),
    /// The page is done with itself and wants to go.
    Done,
    /// It wants an answer.
    Question {
        /// What kind of.
        kind: Kind,
        /// Its words.
        text: String,
        /// What the answer is unless the user writes something else.
        usual: String,
    },
    /// It opens a menu, below this place and as wide as this.
    Menu {
        /// Its left and top edge.
        at: (f64, f64),
        /// At least so wide.
        width: f64,
        /// Its lines.
        items: Vec<MenuItem>,
    },
    /// The menu is not wanted any more.
    MenuGone,
    /// The user pressed the right button, perhaps on a link.
    ContextMenu {
        /// Where the link leads.
        link: Option<String>,
        /// The file of this computer that it means, if it is one.
        file: Option<PathBuf>,
    },
    /// It wants files of the user.
    FilesWanted {
        /// Or else only one.
        several: bool,
    },
    /// The user copied this.
    Copied(String),
    /// The pointer looks like this over what is below it.
    Pointing(Pointing),
    /// Something is loaded for the user.
    Saved(Saved),
    /// Whether the text that was looked for is there.
    Found(bool),
}
