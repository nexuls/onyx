//! Lets the tabs and the readers outside of them share texts, so that each file has one
//! editor and no change is lost on the way (PRV-04).

use gpui_kit::{App, AppContext as _, Context, Entity, Window};
use onyx_core::AbsPath;
use onyx_editor::Link;
use onyx_editor_ui::EditorView;
use onyx_workbench::TabContent;

use super::web::Quiet;
use super::{Files, FilesEvent, Place};
use crate::own_app::View;
use crate::reader::Reader;
use crate::tab::TabView;

/// Where a text goes among the tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    /// The user wants to go on with it there.
    Front,
    /// It only must not get lost.
    Behind,
}

/// What a link to a file leads to.
enum Target {
    Folder,
    Shown(View),
    /// Nothing that Onyx can show, or nothing at all.
    Other,
}

impl Files {
    /// Whether a tab has the text of this file.
    pub(crate) fn has_text(&self, file: &AbsPath, cx: &App) -> bool {
        self.tab_in(View::Text, file, cx).is_some()
    }

    /// Takes a text from a reader into a tab, as it is.
    pub(crate) fn receive(
        &mut self,
        text: Entity<EditorView>,
        spot: Spot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = cx.new(|_| TabView::File {
            view: text,
            kept: true,
        });
        self.listen(&tab, window, cx);
        match spot {
            Spot::Front => self.show_new(tab, window, cx),
            Spot::Behind => self.change(window, cx, |workspace| {
                workspace.focused_mut().tabs.open_behind(tab);
            }),
        }
    }

    /// Whether a tab has the text of this file, or plays it.
    pub(crate) fn has_open(&self, file: &AbsPath, cx: &App) -> bool {
        self.has_text(file, cx) || self.tab_in(View::Film, file, cx).is_some()
    }

    /// Shows the tab that has this text or film.
    pub(crate) fn show_open(&mut self, file: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        let is_film = self.tab_in(View::Film, &file, cx).is_some();
        let view = if is_film { View::Film } else { View::Text };
        self.open_in(view, file, window, cx);
    }

    /// The content of a new tab for a file. A reader that has its text gives it away, with
    /// all that can be undone in it, and a film goes on where it is.
    pub(super) fn view_of(
        &self,
        view: View,
        file: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> TabView {
        let taken = match view {
            View::Film => {
                if let Some(view) = self.take_film_of(&file, window, cx) {
                    return TabView::Player { view, kept: false };
                }
                None
            }
            View::Text => self.readers(cx).into_iter().find_map(|reader| {
                let text = reader.read(cx).text()?;
                let is_it = *text.read(cx).path() == file;
                is_it.then(|| reader.update(cx, |reader, cx| reader.take(window, cx)))?
            }),
            View::Picture | View::Archive | View::Page => None,
        };
        match taken {
            Some(view) => TabView::File { view, kept: false },
            None => TabView::passing(view, file, self.place.around(), window, cx),
        }
    }

    /// Puts texts with changes from the sidebars into tabs, before something could happen
    /// to them. There they are asked about like all others.
    pub(crate) fn keep_texts(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        is_meant: impl Fn(&AbsPath) -> bool,
    ) {
        for reader in self.readers(cx) {
            let text = reader.read(cx).text();
            if text.is_some_and(|text| is_meant(text.read(cx).path())) {
                self.rescue(&reader, window, cx);
            }
        }
    }

    /// Puts the text of one reader into a tab, if it has changes.
    pub(super) fn rescue(
        &mut self,
        reader: &Entity<Reader>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = reader.update(cx, |reader, cx| reader.take_changed(window, cx));
        if let Some(text) = text {
            self.receive(text, Spot::Behind, window, cx);
        }
    }

    /// Tells the sidebars which files are in tabs now.
    pub(super) fn tell_readers(&self, window: &mut Window, cx: &mut Context<Self>) {
        for reader in self.readers(cx) {
            if let Some(file) = reader.read(cx).file() {
                let in_tab = self.has_open(file, cx);
                reader.update(cx, |reader, cx| reader.note_tab(in_tab, window, cx));
            }
        }
    }

    /// Those in the sidebars of all folders.
    pub(super) fn readers(&self, cx: &App) -> Vec<Entity<Reader>> {
        let asides = self.links.values().filter_map(|links| links.aside.as_ref());
        asides
            .map(|aside| aside.read(cx).reader().clone())
            .collect()
    }

    /// Goes where a link in a text leads. Whoever wrote the text has chosen that, so it never
    /// starts a program.
    pub(super) fn follow_link(&mut self, link: Link, window: &mut Window, cx: &mut Context<Self>) {
        let path = match link {
            Link::Web(address) => return self.follow_address(&address, window, cx),
            Link::File(path) => path,
            // The text goes there itself.
            Link::Heading(_) => return,
        };
        let looked = path.clone();
        let target = cx.background_spawn(async move {
            if looked.as_path().is_dir() {
                Target::Folder
            } else {
                View::of(&looked).map_or(Target::Other, Target::Shown)
            }
        });
        cx.spawn_in(window, async move |files, cx| {
            let target = target.await;
            // Fails when the window has closed.
            let _ = files.update_in(cx, |files, window, cx| match target {
                Target::Folder => files.show_folder(path, window, cx),
                Target::Shown(view) => {
                    let view = Self::page_or(view, &path, Quiet::No, cx);
                    files.open_in(view, path, window, cx);
                }
                Target::Other => files.show_in_folder(path, window, cx),
            });
        })
        .detach();
    }

    /// Shows the folder of a file, with the file chosen.
    pub(super) fn show_in_folder(
        &mut self,
        file: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(folder) = file.parent() {
            self.show_folder(folder, window, cx);
            self.choose(&[file], false, cx);
        }
    }

    /// Shows a folder in a new tab, or where Geode has its folders.
    pub(super) fn show_folder(
        &mut self,
        folder: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match &self.place {
            Place::Explorer => self.open_in_front(&TabContent::Folder(folder), window, cx),
            Place::Geode(_) => cx.emit(FilesEvent::FolderWanted(folder)),
        }
    }
}
