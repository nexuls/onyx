//! From what is chosen or typed to an answer, with a look at the disk before a file is saved.

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Window};
use onyx_core::{AbsPath, EntryName, NameRules, NewName, NonEmpty};
use onyx_picker::{Chosen, Count, Spot, Wanted, free_places, look_at};

use super::{PickerBar, PickerEvent, Stage};

impl PickerBar {
    /// Takes what is chosen, if that is enough.
    pub fn accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.stage {
            // Twice the same key must not replace a file. The button does.
            Stage::Looking(_) | Stage::Replacing(_) => return,
            Stage::NewFolder(_) => return self.make_folder(window, cx),
            Stage::Choosing => {}
        }
        match self.question.wanted.clone() {
            Wanted::Files(_) => match self.picked(false) {
                Some(files) => self.finish(files, cx),
                None => {
                    if let Some(folder) = self.only_folder() {
                        cx.emit(PickerEvent::FolderWanted(folder));
                    }
                }
            },
            Wanted::Folders(_) => {
                let here = || NonEmpty::one(self.folder.clone());
                let folders = self.picked(true).unwrap_or_else(here);
                self.finish(folders, cx);
            }
            Wanted::NewFile(_) => match self.new_name(cx) {
                Ok(name) => self.save_at(self.folder.join(name.as_entry_name()), window, cx),
                Err(problem) => self.refuse(&problem, cx),
            },
            Wanted::PlaceFor(names) => self.save_all(names, cx),
        }
    }

    /// What is chosen of one sort, and as many as the program takes.
    pub(super) fn picked(&self, folders: bool) -> Option<NonEmpty<AbsPath>> {
        let fitting = self.picks.iter().filter(|pick| pick.is_folder == folders);
        let most = match self.question.wanted {
            Wanted::Files(Count::Many) | Wanted::Folders(Count::Many) => usize::MAX,
            Wanted::Files(Count::One)
            | Wanted::Folders(Count::One)
            | Wanted::NewFile(_)
            | Wanted::PlaceFor(_) => 1,
        };
        NonEmpty::from_items(fitting.take(most).map(|pick| pick.path.clone()))
    }

    pub(super) fn only_folder(&self) -> Option<AbsPath> {
        match self.picks.as_slice() {
            [pick] if pick.is_folder => Some(pick.path.clone()),
            _ => None,
        }
    }

    pub(super) fn new_name(&self, cx: &App) -> Result<NewName, String> {
        let text = self.name.read(cx).value();
        let name = NewName::parse(text.trim(), NameRules::of_this_system());
        name.map_err(|problem| problem.to_string())
    }

    /// Whether the button can do anything.
    pub(super) fn is_enough(&self, cx: &App) -> bool {
        match &self.question.wanted {
            Wanted::Files(_) => self.picked(false).is_some() || self.only_folder().is_some(),
            Wanted::Folders(_) | Wanted::PlaceFor(_) => true,
            Wanted::NewFile(_) => self.new_name(cx).is_ok(),
        }
    }

    /// The program replaces whatever is there, so the user has to know.
    pub(super) fn save_at(&mut self, path: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        let looked = cx.background_spawn({
            let path = path.clone();
            async move { look_at(&path) }
        });
        self.stage = Stage::Looking(cx.spawn_in(window, async move |bar, cx| {
            let spot = looked.await;
            let _ = bar.update_in(cx, |bar, window, cx| {
                bar.stage = Stage::Choosing;
                match spot {
                    Ok(Spot::Free) => bar.finish(NonEmpty::one(path), cx),
                    Ok(Spot::Taken) => {
                        bar.stage = Stage::Replacing(path);
                        window.focus(&bar.focus, cx);
                    }
                    Ok(Spot::Folder) => {
                        bar.name
                            .update(cx, |input, cx| input.set_value("", window, cx));
                        cx.emit(PickerEvent::FolderWanted(path));
                    }
                    Err(error) => bar.refuse(&error.to_string(), cx),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn save_all(&mut self, names: NonEmpty<EntryName>, cx: &mut Context<Self>) {
        let folder = self.only_folder().unwrap_or_else(|| self.folder.clone());
        let found = cx.background_spawn(async move { free_places(&folder, &names) });
        self.stage = Stage::Looking(cx.spawn(async move |bar, cx| {
            let places = found.await;
            let _ = bar.update(cx, |bar, cx| {
                bar.stage = Stage::Choosing;
                match places {
                    Ok(places) => bar.finish(places, cx),
                    Err(error) => bar.refuse(&error.to_string(), cx),
                }
            });
        }));
        cx.notify();
    }

    pub(super) fn finish(&self, paths: NonEmpty<AbsPath>, cx: &mut Context<Self>) {
        let has_filters = !self.question.filters.is_empty();
        cx.emit(PickerEvent::Done(Chosen {
            paths,
            filter: has_filters.then_some(self.filter),
            choices: self.choices.clone(),
        }));
    }
}
