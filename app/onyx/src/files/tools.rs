//! The buttons beside the path of a folder.

use gpui_kit::assets::IconName;
use onyx_browse_ui::{BrowseView, Tool, ToolPlace};
use onyx_geode_ui::OpenHereInGeode;
use onyx_git_ui::OpenRepository;
use onyx_preview_ui::TogglePreview;
use onyx_ui::Logo;

/// Those that belong to other slices.
pub(super) fn folder_tools() -> Vec<Tool> {
    vec![
        Tool {
            icon: IconName::GitBranch.into(),
            words: "Open Git view".into(),
            action: Box::new(OpenRepository),
            place: ToolPlace::Versioned,
            is_on: |_| false,
        },
        Tool {
            icon: Logo::Geode.into(),
            words: "Open in Geode".into(),
            action: Box::new(OpenHereInGeode),
            place: ToolPlace::Everywhere,
            is_on: |_| false,
        },
        Tool {
            icon: IconName::PanelRight.into(),
            words: "Preview sidebar".into(),
            action: Box::new(TogglePreview),
            place: ToolPlace::Everywhere,
            is_on: BrowseView::shares_room,
        },
    ]
}
