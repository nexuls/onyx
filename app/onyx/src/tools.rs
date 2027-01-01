//! What the [`Tool`]s of the sidebar are called and look like, and the command behind each.
//!
//! The slice with the settings only knows that there are such buttons. The bar in the sidebar
//! and the page of the settings that arranges it take the names from here, so they agree. To
//! add a tool, name it in `onyx_settings` and here; the compiler finds the places.

use gpui_kit::Action;
use gpui_kit::assets::IconName;
use onyx_git_ui::{OpenInsight, OpenRepository, ShowHistory};
use onyx_preview_ui::TogglePreview;
use onyx_settings::Tool;
use onyx_terminal_ui::OpenShell;
use onyx_transfer_ui::{NewFile, NewFolder, Redo, Undo};
use onyx_workbench_ui::{NewTab, ReopenTab, SplitDown, SplitRight};

use crate::settings::ShowShortcuts;
use crate::terminal::OpenTerminal;
use crate::usage::OpenUsage;
use crate::visiting::JoinPresentation;
use crate::web::OpenBrowser;

/// Its icon, and its name for people.
pub(crate) const fn face(tool: Tool) -> (IconName, &'static str) {
    match tool {
        Tool::Terminal => (IconName::SquareTerminal, "Open a terminal"),
        Tool::OtherTerminal => (IconName::AppWindow, "Open the system's terminal"),
        Tool::Browser => (IconName::Globe, "Open a browser tab"),
        Tool::JoinPresentation => (IconName::Presentation, "Join a presentation"),
        Tool::DiskUsage => (IconName::ChartPie, "Disk usage"),
        Tool::GitView => (IconName::GitBranch, "Git view"),
        Tool::GitInsight => (IconName::ChartNoAxesCombined, "Git insight"),
        Tool::GitHistory => (IconName::RotateCcwClock, "Git history"),
        Tool::NewFolder => (IconName::FolderPlus, "New folder"),
        Tool::NewFile => (IconName::FilePlus, "New empty file"),
        Tool::Undo => (IconName::Undo2, "Undo the last file change"),
        Tool::Redo => (IconName::Redo2, "Redo the file change"),
        Tool::Trash => (IconName::Trash, "Open the trash"),
        Tool::NewTab => (IconName::SquarePlus, "Open a new tab"),
        Tool::ReopenTab => (IconName::RotateCcw, "Reopen the closed tab"),
        Tool::SplitRight => (IconName::Columns2, "Split to the right"),
        Tool::SplitDown => (IconName::Rows2, "Split downwards"),
        Tool::Preview => (IconName::PanelRight, "Preview beside the files"),
        Tool::Brightness => (IconName::SunMoon, "Switch light and dark"),
        Tool::Themes => (IconName::Palette, "Choose a theme"),
        Tool::Shortcuts => (IconName::Keyboard, "Show keyboard shortcuts"),
    }
}

/// What a press on a tool does.
pub(crate) enum Deed {
    /// Sends a command, as its key does.
    Send(Box<dyn Action>),
    /// There is no command for these, and the window does them itself.
    OpenTrash,
    SwitchBrightness,
    ShowThemes,
}

pub(crate) fn deed(tool: Tool) -> Deed {
    let command: Box<dyn Action> = match tool {
        Tool::Terminal => Box::new(OpenShell),
        Tool::OtherTerminal => Box::new(OpenTerminal),
        Tool::Browser => Box::new(OpenBrowser),
        Tool::JoinPresentation => Box::new(JoinPresentation),
        Tool::DiskUsage => Box::new(OpenUsage),
        Tool::GitView => Box::new(OpenRepository),
        Tool::GitInsight => Box::new(OpenInsight),
        Tool::GitHistory => Box::new(ShowHistory),
        Tool::NewFolder => Box::new(NewFolder),
        Tool::NewFile => Box::new(NewFile),
        Tool::Undo => Box::new(Undo),
        Tool::Redo => Box::new(Redo),
        Tool::NewTab => Box::new(NewTab),
        Tool::ReopenTab => Box::new(ReopenTab),
        Tool::SplitRight => Box::new(SplitRight),
        Tool::SplitDown => Box::new(SplitDown),
        Tool::Preview => Box::new(TogglePreview),
        Tool::Shortcuts => Box::new(ShowShortcuts),
        Tool::Trash => return Deed::OpenTrash,
        Tool::Brightness => return Deed::SwitchBrightness,
        Tool::Themes => return Deed::ShowThemes,
    };
    Deed::Send(command)
}
