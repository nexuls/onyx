//! What concerns the tabs that show folders.

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::{App, Context, Entity, Window};
use onyx_browse::{Habits, ViewSettings};
use onyx_browse_ui::{BrowseEvent, BrowseView};
use onyx_core::AbsPath;
use onyx_ui::ActiveSettings as _;
use onyx_workbench::TabContent;

use super::git::look_again;
use super::{Files, FilesEvent};
use crate::aside::Aside;
use crate::versions::Versioned;

impl Files {
    pub(super) fn on_browse_event(
        &mut self,
        view: &Entity<BrowseView>,
        event: &BrowseEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            BrowseEvent::FolderChanged => {
                let folder = view.read(cx).folder().clone();
                if let Some(versions) = self.versions(view, cx) {
                    versions.go_to(folder.clone(), cx);
                }
                if cx.settings::<Habits>().remembers {
                    let settings = self.memory.read(cx).view_of(&folder, cx);
                    view.update(cx, |view, cx| view.show_as(settings, cx));
                }
                // The tab says something else now.
                self.workspace.update(cx, |_, cx| cx.notify());
            }
            BrowseEvent::Refreshed => {
                if let Some(versions) = self.versions(view, cx) {
                    versions.refresh(cx);
                }
            }
            BrowseEvent::SettingsChanged => {
                let settings = view.read(cx).settings();
                let folder = view.read(cx).folder().clone();
                let is_own = cx.settings::<Habits>().remembers;
                self.memory.update(cx, |memory, cx| {
                    if is_own {
                        memory.remember_view_of(folder, settings, cx);
                    } else {
                        memory.remember_view(settings, cx);
                    }
                });
            }
            BrowseEvent::FileOpened(file) => self.open_file(file.clone(), window, cx),
            BrowseEvent::FileOpenedBehind(file) => {
                self.open_file_behind(file.clone(), window, cx);
            }
            BrowseEvent::LookWanted => cx.emit(FilesEvent::LookWanted),
            BrowseEvent::RenameWanted { item, name } => cx.emit(FilesEvent::RenameWanted {
                item: item.clone(),
                name: name.clone(),
            }),
            BrowseEvent::FilesDropped { files, into } => Self::pass_on(files, into, cx),
            // The preview beside the files listens itself.
            BrowseEvent::Chosen(_) | BrowseEvent::FilesChanged | BrowseEvent::Resized => {}
            BrowseEvent::NewTabWanted(folder) => self.open_behind(folder.clone(), window, cx),
        }
    }

    /// Shows or hides the preview beside the files, if there are any.
    pub(crate) fn toggle_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(aside) = self.aside(cx).cloned() {
            aside.update(cx, |aside, cx| aside.toggle(window, cx));
        }
    }

    /// Reads the properties again that are shown beside files, because files were changed.
    pub(crate) fn refresh_asides(&self, window: &Window, cx: &mut Context<Self>) {
        for aside in self.links.values().filter_map(|links| links.aside.as_ref()) {
            aside.update(cx, |aside, cx| aside.refresh(window, cx));
        }
    }

    /// The preview beside the files of the tab in front, if it shows any.
    pub(crate) fn aside(&self, cx: &App) -> Option<&Entity<Aside>> {
        let links = self.links.get(&self.current(cx).entity_id())?;
        links.aside.as_ref()
    }

    /// Lists folders again whose changes nobody would notice, as on some network
    /// drives.
    pub(crate) fn refresh_if_not_live(&mut self, cx: &mut Context<Self>) {
        // Every pane may show a folder, not only the focused one.
        let panes = self.workspace.read(cx).workspace().panes();
        let tabs: Vec<_> = panes.map(|pane| pane.tabs.current().clone()).collect();
        for tab in &tabs {
            look_again(tab, cx);
        }
        let views = tabs.iter().map(|tab| tab.read(cx).files().cloned());
        let views: Vec<_> = views.collect();
        for view in views.into_iter().flatten() {
            view.update(cx, |view, _| view.refresh_if_not_live());
            if let Some(versions) = self.versions(&view, cx) {
                versions.look_again(cx);
            }
        }
    }

    /// Looks again when another tab comes to the front. The user may have made a
    /// repository in a terminal beside it.
    pub(super) fn note_front(&mut self, cx: &mut Context<Self>) {
        let tab = self.current(cx).clone();
        let front = tab.entity_id();
        let before = self.front.replace(front);
        if before == Some(front) {
            return;
        }
        self.note_film(before, cx);
        look_again(&tab, cx);
        let links = self.links.get(&front);
        if let Some(versions) = links.and_then(|links| links.versions.as_ref()) {
            versions.look_again(cx);
        }
    }

    /// What follows the repository of a view.
    fn versions(&self, view: &Entity<BrowseView>, cx: &App) -> Option<&Versioned> {
        let mut tabs = self.tabs(cx).into_iter();
        let tab = tabs.find(|tab| tab.read(cx).files() == Some(view))?;
        self.links.get(&tab.entity_id())?.versions.as_ref()
    }

    /// Chooses files that have just arrived, if they are in the folder on screen.
    /// Something the user made anew gets its name now.
    pub(crate) fn choose(&mut self, paths: &[AbsPath], made: bool, cx: &mut Context<Self>) {
        let Some(view) = self.view(cx).cloned() else {
            return;
        };
        let folder = view.read(cx).folder().clone();
        let here = paths
            .iter()
            .filter(|path| path.parent().as_ref() == Some(&folder));
        let mut names: Vec<_> = here.filter_map(AbsPath::name).collect();
        view.update(cx, |view, cx| match names.pop() {
            Some(name) if made => view.rename_when_there(name, cx),
            Some(last) => view.choose(names.into_iter().chain([last]), cx),
            None => {}
        });
    }

    /// Shows in every open folder which files were cut.
    pub(crate) fn show_cut(&mut self, cut: &Rc<HashSet<AbsPath>>, cx: &mut Context<Self>) {
        if Rc::ptr_eq(&self.cut, cut) {
            return;
        }
        self.cut = Rc::clone(cut);
        for view in self.all(cx) {
            view.update(cx, |view, cx| view.set_cut(Rc::clone(cut), cx));
        }
    }

    /// Goes home from every folder that has just left with its drive.
    pub(crate) fn leave(&self, gone: &[AbsPath], home: &AbsPath, cx: &mut Context<Self>) {
        for view in self.all(cx) {
            view.update(cx, |view, cx| {
                let folder = view.folder().as_path();
                if gone.iter().any(|gone| folder.starts_with(gone.as_path())) {
                    view.go_to(home.clone(), cx);
                }
            });
        }
    }

    /// Every open folder.
    fn all(&self, cx: &App) -> Vec<Entity<BrowseView>> {
        let tabs = self.tabs(cx).into_iter();
        tabs.filter_map(|tab| tab.read(cx).files().cloned())
            .collect()
    }

    /// How folders are shown: as the current one, or as the one changed last. If each has
    /// its own way, as those that have none.
    pub(crate) fn settings(&self, cx: &App) -> ViewSettings {
        let is_same = !cx.settings::<Habits>().remembers;
        let view = self.view(cx).filter(|_| is_same);
        let view = view.map(|view| view.read(cx).settings());
        view.unwrap_or_else(|| self.memory.read(cx).view())
    }

    /// How a new tab shows its files, if it has any.
    pub(super) fn view_for(&self, content: &TabContent, cx: &App) -> ViewSettings {
        if let TabContent::Folder(folder) = content
            && cx.settings::<Habits>().remembers
        {
            return self.memory.read(cx).view_of(folder, cx);
        }
        self.settings(cx)
    }

    /// Changes how every open folder is shown, and those opened later. Folders with a way of
    /// their own keep it.
    pub(crate) fn change_settings(
        &mut self,
        cx: &mut Context<Self>,
        change: impl Fn(&mut ViewSettings),
    ) {
        let mut settings = self.settings(cx);
        change(&mut settings);
        for view in self.all(cx) {
            let folder = view.read(cx).folder().clone();
            if self.memory.read(cx).own_view(&folder, cx).is_some() {
                continue;
            }
            view.update(cx, |view, cx| {
                let mut settings = view.settings();
                change(&mut settings);
                view.show_as(settings, cx);
            });
        }
        self.memory
            .update(cx, |memory, cx| memory.remember_view(settings, cx));
        cx.notify();
    }

    /// Shows a folder in the current tab, or in a new one if that shows something
    /// else.
    pub(crate) fn go_to(&mut self, folder: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.view(cx).cloned() {
            view.update(cx, |view, cx| view.go_to(folder, cx));
            self.focus(window, cx);
        } else {
            self.open_in_front(&TabContent::Folder(folder), window, cx);
        }
    }
}
