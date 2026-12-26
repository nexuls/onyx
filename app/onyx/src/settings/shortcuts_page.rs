//! The page with every key and what it does.
//!
//! The keys come from the bindings in use, so the page is always right.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, div};
use onyx_ui::components::{SettingsGroup, SettingsRow};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, Shortcut, ShortcutGroup, ToHsla as _};

use super::{Page, SettingsView};

impl SettingsView {
    /// Leaves only what is searched for, unless the search is for the page.
    pub(super) fn shortcuts_page(&self, cx: &Context<Self>) -> Div {
        let query = self.query(cx);
        let whole = Page::Shortcuts.is_about(&query);
        let groups = self.shortcuts.iter().filter_map(|group| {
            let whole = whole || group.title.to_lowercase().contains(&query);
            let shortcuts = group.shortcuts.iter();
            let rows: Vec<_> = shortcuts
                .filter(|shortcut| whole || shortcut.is_about(&query, cx))
                .map(|shortcut| row(shortcut, cx))
                .collect();
            let ShortcutGroup { title, .. } = group;
            (!rows.is_empty()).then(|| SettingsGroup::new(*title).children(rows))
        });
        div()
            .flex()
            .flex_col()
            .gap(space::LARGE)
            .children(groups.collect::<Vec<_>>())
    }
}

fn row(shortcut: &Shortcut, cx: &Context<SettingsView>) -> SettingsRow {
    let muted = cx.strata().palette().muted.hsla();
    let mut keys = shortcut.keys(cx).into_iter();
    let row = SettingsRow::new(shortcut.title).children(keys.next());
    if shortcut.is_row() {
        row.child(div().text_size(text::SMALL).text_color(muted).child("to"))
            .children(keys)
    } else {
        row.children(keys)
    }
}
