//! What is on each page. One file each says it, and none of them draws.

use gpui_kit::App;

use super::setting::Section;
use super::{Page, SettingsView};

mod advanced;
mod appearance;
mod apps;
mod browser;
mod editor;
mod folders;
mod general;
mod git;
mod operations;
mod player;
mod preview;
mod sidebar;
mod terminal;

/// The lines of a page. Themes, icons and shortcuts are no lines, and drawn on their own.
pub(super) fn sections(view: &SettingsView, page: Page, cx: &App) -> Vec<Section> {
    match page {
        Page::General => general::sections(view, cx),
        Page::Appearance => appearance::sections(view, cx),
        Page::Icons | Page::Shortcuts => Vec::new(),
        Page::Sidebar => sidebar::sections(view, cx),
        Page::Files => folders::sections(view, cx),
        Page::Operations => operations::sections(cx),
        Page::Apps => apps::sections(view),
        Page::Preview => preview::sections(view, cx),
        Page::Editor => editor::sections(cx),
        Page::Terminal => terminal::sections(view, cx),
        Page::Player => player::sections(view, cx),
        Page::Git => git::sections(view, cx),
        Page::Browser => browser::sections(view, cx),
        Page::Advanced => advanced::sections(view, cx),
    }
}
