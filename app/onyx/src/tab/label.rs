//! What a tab says about its content.

use gpui_kit::SharedString;
use gpui_kit::assets::IconName;
use onyx_core::AbsPath;
use onyx_workbench_ui::{TabLabel, TabState};

/// The name of the folder. The home folder has one of its own.
pub(super) fn of_folder(folder: &AbsPath, home: Option<&AbsPath>) -> TabLabel {
    let is_home = home == Some(folder);
    let (title, icon) = if is_home {
        ("Home".into(), IconName::House)
    } else {
        (name(folder), IconName::Folder)
    };
    TabLabel {
        title,
        icon,
        folder: Some(folder.clone()),
        state: TabState::Idle,
    }
}

/// The name of the file, marked if closing it would lose something.
pub(super) fn of_file(file: &AbsPath, unsaved: bool) -> TabLabel {
    TabLabel {
        title: name(file),
        icon: IconName::FileText,
        folder: None,
        state: if unsaved {
            TabState::Unsaved
        } else {
            TabState::Idle
        },
    }
}

/// The last part of a path, or all of it for the root of a drive.
fn name(path: &AbsPath) -> SharedString {
    match path.name() {
        Some(name) => name.display().to_string().into(),
        None => path.as_path().display().to_string().into(),
    }
}
