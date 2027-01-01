//! Geode: one folder as a workspace, in place of the explorer.
//!
//! The name is of the plain stone that shows its crystals once it is opened. The
//! folder lies in the sidebar as a tree, and the tabs beside it hold its files.
//! These tabs are others than those of the explorer, which wait unchanged below.
//! Several folders can be open together, each with tabs of its own.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Subscription, Window};
use onyx_core::AbsPath;
use onyx_geode_ui::{NextGeode, OpenHereInGeode, OpenInGeode, PreviousGeode, ToggleGeode};
use onyx_ui::Logo;
use onyx_workbench::TabContent;

use super::Shell;
use super::closing::Leaving;
use super::geode_folder::Geode;
use crate::files::Files;
use crate::tab::TabView;

impl Shell {
    /// Listens to the tabs that come on screen.
    pub(super) fn hear(
        files: &Entity<Files>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> [Subscription; 2] {
        [
            cx.observe(files, |shell, _, cx| shell.note_current(cx)),
            cx.subscribe_in(files, window, Self::on_files_event),
        ]
    }

    /// The sidebar marks what the current tab shows, and the bars tell about all of them.
    pub(super) fn note_current(&mut self, cx: &mut Context<Self>) {
        let files = self.files.read(cx);
        if let Some(geode) = &self.geode {
            let file = match files.current(cx).read(cx).content(cx) {
                TabContent::File(file)
                | TabContent::Viewed(file)
                | TabContent::Played(file)
                | TabContent::Page(file)
                | TabContent::Archive(file) => Some(file),
                TabContent::Folder(_)
                | TabContent::Website { .. }
                | TabContent::Terminal(_)
                | TabContent::Start(_)
                | TabContent::Visit(_)
                | TabContent::Repository(_)
                | TabContent::Insight(_)
                | TabContent::Usage(_)
                | TabContent::Changes(_)
                | TabContent::FileHistory(_)
                | TabContent::FolderHistory(_)
                | TabContent::Change { .. }
                | TabContent::Commit { .. } => None,
            };
            geode.tree.update(cx, |tree, cx| tree.set_current(file, cx));
            let folder = geode.folder.clone();
            self.foot.update(cx, |foot, cx| foot.set_folder(folder, cx));
        } else {
            let folder = files.folder(cx);
            let places = &self.places;
            places.update(cx, |places, cx| places.set_folder(&folder, cx));
            self.foot.update(cx, |foot, cx| foot.set_folder(folder, cx));
        }
        let tree = self.geode.as_ref().map(|geode| &geode.tree);
        self.files
            .clone()
            .update(cx, |files, cx| self.bars.follow(files, tree, cx));
        cx.notify();
    }

    /// All tabs, also those that cannot be seen now. Those on screen come first.
    pub(super) fn all_files(&self) -> Vec<Entity<Files>> {
        let geodes = self.geodes.iter().map(|geode| &geode.files);
        let all = std::iter::once(&self.explorer).chain(geodes);
        let below = all.filter(|files| **files != self.files);
        std::iter::once(&self.files).chain(below).cloned().collect()
    }

    /// Brings a folder on screen in Geode, as it was left there.
    pub(super) fn enter_geode(
        &mut self,
        folder: &AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.questions.read(cx).asks() {
            return;
        }
        self.close_dialog(window, cx);
        if self
            .geode
            .as_ref()
            .is_some_and(|geode| geode.folder == *folder)
        {
            return;
        }
        let memory = self.memory.clone();
        let left = memory.update(cx, |memory, cx| memory.enter_geode(folder, cx));
        let known = self.geodes.iter().find(|geode| geode.folder == *folder);
        if let Some(known) = known {
            known.look_again(cx);
        }
        let geode = known.cloned().unwrap_or_else(|| {
            let geode = self.make_geode(left, window, cx);
            self.geodes.push(geode.clone());
            geode
        });
        let first = self.focus_of(&geode, cx);
        self.show_files(geode.files.clone(), Some(geode), window, cx);
        self.note_current(cx);
        // Nothing is open yet, so the first keys choose a file.
        let current = self.files.read(cx).current(cx).read(cx).content(cx);
        if matches!(current, TabContent::Start(_)) && self.sidebar.is_open() {
            window.focus(&first, cx);
        }
    }

    /// Goes back to the explorer. What is open in Geode stays open.
    pub(super) fn show_explorer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.geode.is_some() {
            self.show_files(self.explorer.clone(), None, window, cx);
            self.memory.update(cx, |memory, cx| memory.hide_geodes(cx));
            self.note_current(cx);
        }
    }

    /// Puts other tabs on screen: those of a folder in Geode, or of the explorer.
    fn show_files(
        &mut self,
        files: Entity<Files>,
        geode: Option<Geode>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.file_events = Self::hear(&files, window, cx);
        files.update(cx, |files, cx| files.focus(window, cx));
        let files_before = std::mem::replace(&mut self.files, files);
        let geode_before = std::mem::replace(&mut self.geode, geode);
        self.bars.leave(files_before.read(cx).place().clone());
        self.passage
            .start(files_before, geode_before, &self.files, window, cx);
    }

    /// Which of the two is on screen.
    pub(super) const fn on_screen(&self) -> Logo {
        if self.geode.is_some() {
            Logo::Geode
        } else {
            Logo::Onyx
        }
    }

    /// Goes to the explorer, or to Geode: to the last folder there, or else to the one
    /// that the explorer shows.
    pub(super) fn switch_to(&mut self, which: Logo, window: &mut Window, cx: &mut Context<Self>) {
        if self.questions.read(cx).asks() {
            return;
        }
        self.close_dialog(window, cx);
        match which {
            Logo::Onyx => self.show_explorer(window, cx),
            Logo::Geode if self.geode.is_some() => {}
            Logo::Geode => {
                let last = self.memory.read(cx).session().geodes.last();
                let last = last.map(|geode| geode.folder.clone());
                let folder = last.unwrap_or_else(|| self.files.read(cx).folder(cx));
                self.enter_geode(&folder, window, cx);
            }
        }
    }

    /// Shows the next folder in Geode, or the one before. From the explorer, it
    /// goes back to the last one.
    fn step_geode(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let geodes = &self.memory.read(cx).session().geodes;
        let next = if self.geode.is_some() {
            geodes.beside(forward)
        } else {
            geodes.last()
        };
        if let Some(folder) = next.map(|geode| geode.folder.clone()) {
            self.enter_geode(&folder, window, cx);
        }
    }

    /// The tabs of a folder in Geode. `None` if it was not on screen since the
    /// start, so that nothing can be lost with it.
    pub(super) fn files_of(&self, folder: &AbsPath) -> Option<&Entity<Files>> {
        let mut geodes = self.geodes.iter();
        let geode = geodes.find(|geode| geode.folder == *folder);
        geode.map(|geode| &geode.files)
    }

    /// Closes a folder in Geode, but asks first if something would be lost.
    pub(super) fn close_geode(
        &mut self,
        folder: &AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.questions.read(cx).asks() {
            return;
        }
        if !self.ask_before(Leaving::Geode(folder.clone()), window, cx) {
            self.drop_geode(folder, window, cx);
        }
    }

    /// Closes a folder in Geode, whatever is lost with it. The next one takes its
    /// place, or the explorer.
    pub(super) fn drop_geode(
        &mut self,
        folder: &AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.memory
            .update(cx, |memory, cx| memory.close_geode(folder, cx));
        self.geodes.retain(|geode| geode.folder != *folder);
        if self
            .geode
            .as_ref()
            .is_some_and(|geode| geode.folder == *folder)
        {
            let next = self.memory.read(cx).session().geodes.shown();
            match next.map(|geode| geode.folder.clone()) {
                Some(next) => self.enter_geode(&next, window, cx),
                None => self.show_explorer(window, cx),
            }
        }
        cx.notify();
    }

    /// Brings on screen whatever has this tab.
    pub(super) fn show_tab(
        &mut self,
        tab: &Entity<TabView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let has = |files: &Entity<Files>| files.read(cx).tabs(cx).contains(tab);
        if has(&self.explorer) {
            self.show_explorer(window, cx);
        } else if let Some(geode) = self.geodes.iter().find(|geode| has(&geode.files)) {
            self.enter_geode(&geode.folder.clone(), window, cx);
        }
        let files = self.files.clone();
        files.update(cx, |files, cx| files.show(tab, window, cx));
    }

    pub(super) fn with_geode<E: InteractiveElement>(frame: E, cx: &mut Context<Self>) -> E {
        frame
            .on_action(cx.listener(|shell, _: &ToggleGeode, window, cx| {
                let other = match shell.on_screen() {
                    Logo::Geode => Logo::Onyx,
                    Logo::Onyx => Logo::Geode,
                };
                shell.switch_to(other, window, cx);
            }))
            .on_action(cx.listener(|shell, _: &OpenInGeode, window, cx| {
                let folder = shell.folder_in_question(window, cx);
                shell.enter_geode(&folder, window, cx);
            }))
            .on_action(cx.listener(|shell, _: &OpenHereInGeode, window, cx| {
                let folder = shell.files.read(cx).folder(cx);
                shell.enter_geode(&folder, window, cx);
            }))
            .on_action(cx.listener(|shell, _: &NextGeode, window, cx| {
                shell.step_geode(true, window, cx);
            }))
            .on_action(cx.listener(|shell, _: &PreviousGeode, window, cx| {
                shell.step_geode(false, window, cx);
            }))
    }
}
