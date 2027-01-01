//! Opens the page with the disk usage, tells it about drives, and goes where it points.

use gpui_kit::{App, Context, Entity, Window};
use onyx_places_ui::PlacesView;
use onyx_usage_ui::{UsageEvent, UsageView};
use onyx_workbench::TabContent;

use super::Files;
use crate::tab::TabView;

impl Files {
    /// Shows all drives. There is at most one such tab, with the last result in it.
    pub(crate) fn open_usage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_it = |tab: &Entity<TabView>| tab.read(cx).usage().is_some();
        if let Some(tab) = self.tabs(cx).into_iter().find(is_it) {
            self.show(&tab, window, cx);
            return;
        }
        let folder = self.folder(cx);
        self.open_in_front(&TabContent::Usage(folder), window, cx);
    }

    /// The sidebar knows which drives are there, and which colours they have.
    pub(super) fn follow_drives(&self, view: &Entity<UsageView>, cx: &mut App) {
        let tell = |view: &mut UsageView, places: Entity<PlacesView>, cx: &mut Context<_>| {
            let drives = places.read(cx).mounted();
            view.set_drives(drives, cx);
        };
        view.update(cx, |view, cx| {
            tell(view, self.places.clone(), cx);
            cx.observe(&self.places, tell).detach();
        });
    }

    pub(super) fn on_usage_event(
        &mut self,
        _: &Entity<UsageView>,
        event: &UsageEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            UsageEvent::FolderWanted(folder) => self.show_folder(folder.clone(), window, cx),
            UsageEvent::FileWanted(file) => self.show_in_folder(file.clone(), window, cx),
            UsageEvent::TitleChanged => self.workspace.update(cx, |_, cx| cx.notify()),
        }
    }
}
