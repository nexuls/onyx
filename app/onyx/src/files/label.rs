//! What a tab says about the folder in it.

use gpui_kit::SharedString;
use gpui_kit::assets::IconName;
use onyx_browse_ui::BrowseView;
use onyx_core::AbsPath;
use onyx_workbench_ui::TabLabel;

/// The name of the folder. The home folder has one of its own.
pub(super) fn label(view: &BrowseView, home: Option<&AbsPath>) -> TabLabel {
    let folder = view.folder();
    let is_home = home == Some(folder);
    let title: SharedString = match folder.name() {
        _ if is_home => "Home".into(),
        Some(name) => name.display().to_string().into(),
        None => folder.as_path().display().to_string().into(),
    };
    let icon = if is_home {
        IconName::House
    } else {
        IconName::Folder
    };
    TabLabel {
        title,
        icon,
        folder: Some(folder.clone()),
    }
}
