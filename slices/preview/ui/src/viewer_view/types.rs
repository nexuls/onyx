//! What a viewer is told, and what it tells the app.

use std::time::SystemTime;

use gpui_kit::Action;
use gpui_kit::assets::IconName;
use onyx_core::{AbsPath, Category};

use crate::TalkStep;

/// Where to go from a file in a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// To the one after it.
    Next,
    /// To the one before it.
    Previous,
    /// A line down, which is the same in a list.
    Down,
    /// A line up.
    Up,
}

/// What a card shows. The same again needs no second look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Looked {
    /// The file or folder.
    pub path: AbsPath,
    /// What sort of file it seems to be.
    pub category: Category,
    /// When it was changed last.
    pub modified: Option<SystemTime>,
}

/// What the app has to do or to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewerEvent {
    /// The tab shows another file now.
    FileChanged,
    /// The card shall show another file.
    StepWanted(Step),
    /// The user wants to open what the card shows.
    OpenWanted,
    /// The user wants to change the file of the tab as a text.
    TextWanted,
    /// The document of the tab is presented, or not any more.
    Talk(TalkStep),
    /// The user has seen enough of the card.
    Closed,
}

/// A button that the app adds. It sends a command, which the app hears.
pub struct ViewerTool {
    /// How it looks.
    pub icon: IconName,
    /// What it does, in words.
    pub words: &'static str,
    /// The command.
    pub action: Box<dyn Action>,
}
