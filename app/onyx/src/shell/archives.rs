//! Unpacks and makes archives: the `archive` slice reads and writes them, and the `transfer`
//! slice puts what comes out in its place.

use std::ops::ControlFlow;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Task, Window};
use onyx_archive::{Packer, Password, Recipe, Room, Top, Watcher, common_folder, extract, pack};
use onyx_archive_ui::{
    Ask, AskEvent, AskView, Asker, Asks, Compress, CompressEvent, CompressView, ExtractHere,
    ExtractToFolder,
};
use onyx_core::{AbsPath, ByteSize, NewName, NonEmpty};
use onyx_transfer::{Amount, Make, Request, Site, Verb};

use super::Shell;
use super::dialog::Content;

const EXTRACT: Verb = Verb {
    doing: "extracting",
    done: "Extracted",
};

const COMPRESS: Verb = Verb {
    doing: "compressing to",
    done: "Compressed to",
};

/// The questions of jobs with archives.
pub(super) struct Archives {
    pub(super) asker: Asker,
    /// Those that wait until the first one has its answer.
    waiting: Vec<Ask>,
    _hearing: Task<()>,
}

impl Archives {
    pub(super) fn new(window: &Window, cx: &mut Context<Shell>) -> Self {
        let (asker, asks) = onyx_archive_ui::asker();
        Self {
            asker,
            waiting: Vec::new(),
            _hearing: Self::hear(asks, window, cx),
        }
    }

    fn hear(asks: Asks, window: &Window, cx: &mut Context<Shell>) -> Task<()> {
        cx.spawn_in(window, async move |shell, cx| {
            while let Ok(ask) = asks.recv().await {
                let asked = shell.update_in(cx, |shell, window, cx| {
                    shell.archives.waiting.push(ask);
                    shell.ask_for_archive(window, cx);
                });
                if asked.is_err() {
                    return;
                }
            }
        })
    }
}

impl Shell {
    pub(super) fn with_archives<E: InteractiveElement>(frame: E, cx: &mut Context<Self>) -> E {
        frame
            .on_action(cx.listener(|shell, _: &ExtractHere, _, cx| {
                shell.extract_chosen(Top::AsNeeded, cx);
            }))
            .on_action(cx.listener(|shell, _: &ExtractToFolder, _, cx| {
                shell.extract_chosen(Top::Folder, cx);
            }))
            .on_action(cx.listener(|shell, _: &Compress, window, cx| {
                shell.ask_how_to_compress(window, cx);
            }))
    }

    /// Every chosen archive goes to its own folder.
    fn extract_chosen(&self, top: Top, cx: &mut Context<Self>) {
        let Some(items) = self.chosen(cx) else {
            return;
        };
        let makes = items.iter().filter_map(|archive| {
            let into = archive.parent()?;
            Some(self.extracting(archive.clone(), into, top))
        });
        if let Some(makes) = NonEmpty::from_items(makes) {
            let verb = EXTRACT;
            self.transfers.update(cx, |model, cx| {
                model.run(Request::Make { makes, verb }, cx);
            });
        }
    }

    fn extracting(&self, archive: AbsPath, into: AbsPath, top: Top) -> Make {
        let asker = self.archives.asker.clone();
        let subject = archive.clone();
        let make = Make::new(subject, into, move |site| {
            let (finished, workshop) = (site.folder().clone(), site.workshop().clone());
            let room = Room {
                finished: &finished,
                workshop: &workshop,
            };
            let mut watch = Watch {
                site,
                asker: &asker,
                archive: &archive,
            };
            extract(&archive, top, room, &mut watch).map_err(|error| error.to_string())
        });
        make.by_size()
    }

    fn ask_how_to_compress(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(items) = self.chosen(cx) else {
            return;
        };
        let view = cx.new(|cx| CompressView::new(items, window, cx));
        let events = cx.subscribe_in(&view, window, |shell, _, event, window, cx| {
            if let CompressEvent::Wanted {
                items,
                name,
                recipe,
            } = event
            {
                shell.compress(items.clone(), name, recipe.clone(), cx);
            }
            shell.close_dialog(window, cx);
        });
        view.update(cx, |view, cx| view.focus(window, cx));
        self.show_dialog(Content::Compress(view), events, window, cx);
    }

    /// The archive comes beside the files, or above them if they are in several folders.
    fn compress(
        &self,
        items: NonEmpty<AbsPath>,
        name: &NewName,
        recipe: Recipe,
        cx: &mut Context<Self>,
    ) {
        let Some(into) = common_folder(&items) else {
            return;
        };
        let name = name.as_entry_name().clone();
        let make = Make::new(into.join(&name), into, move |site| {
            let (file, avoid) = (site.folder().join(&name), site.workshop().clone());
            let mut pen = Pen(site);
            pack(&items, &file, &avoid, &recipe, &mut pen).map_err(|error| error.to_string())
        });
        let (makes, verb) = (NonEmpty::one(make), COMPRESS);
        self.transfers.update(cx, |model, cx| {
            model.run(Request::Make { makes, verb }, cx);
        });
    }

    /// Shows the next question, unless there is one.
    fn ask_for_archive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.content(), Some(Content::Archive(_))) || self.archives.waiting.is_empty() {
            return;
        }
        let ask = self.archives.waiting.remove(0);
        let view = cx.new(|cx| AskView::new(ask, window, cx));
        let events = cx.subscribe_in(&view, window, |shell, _, AskEvent, window, cx| {
            shell.close_dialog(window, cx);
        });
        let has_keys = !self.questions.read(cx).asks();
        if has_keys {
            view.update(cx, |view, cx| view.focus(window, cx));
        }
        self.show_dialog(Content::Archive(view), events, window, cx);
    }

    /// To be called when a dialog has gone.
    pub(super) fn after_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_for_archive(window, cx);
    }
}

/// Goes between the two slices, on the thread of the job.
struct Watch<'a, 's, 'w> {
    site: &'a mut Site<'s, 'w>,
    asker: &'a Asker,
    archive: &'a AbsPath,
}

impl Watcher for Watch<'_, '_, '_> {
    fn go_on(&self) -> ControlFlow<()> {
        self.site.go_on()
    }

    fn read(&mut self, bytes: u64, at: &AbsPath) {
        self.site.done(at, Amount { items: 0, bytes });
    }

    fn problem(&mut self, words: String) {
        self.site.problem(words);
    }

    fn accepts(&mut self, size: ByteSize) -> bool {
        let job = &*self.site;
        self.asker.accepts(self.archive, size, &|| job.go_on())
    }

    fn password(&mut self, again: bool) -> Option<Password> {
        let job = &*self.site;
        self.asker.password(self.archive, again, &|| job.go_on())
    }
}

/// The same for a new archive.
struct Pen<'a, 's, 'w>(&'a mut Site<'s, 'w>);

impl Packer for Pen<'_, '_, '_> {
    fn go_on(&self) -> ControlFlow<()> {
        self.0.go_on()
    }

    fn expect(&mut self, items: u64, bytes: u64) {
        self.0.expect(Amount { items, bytes });
    }

    fn done(&mut self, at: &AbsPath, items: u64, bytes: u64) {
        self.0.done(at, Amount { items, bytes });
    }

    fn problem(&mut self, words: String) {
        self.0.problem(words);
    }
}
