//! Unpacks and makes archives: the `archive` slice reads and writes them, and the `transfer`
//! slice puts what comes out in its place.

use gpui_kit::prelude::*;
use gpui_kit::{ClipboardItem, Context, Task, Window};
use onyx_archive::{Recipe, Room, Source, Take, Top, common_folder, extract, pack};
use onyx_archive_ui::{
    ArchiveEvent, Ask, AskEvent, AskView, Asker, Asks, Compress, CompressEvent, CompressView,
    ExtractHere, ExtractToFolder, LookInside, Wanted,
};
use onyx_core::{AbsPath, NewName, NonEmpty};
use onyx_transfer::{Make, Request, Verb};

use self::between::{Pen, Watch};
use super::Shell;
use super::dialog::Content;

mod between;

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
    /// What was copied in a tab, with the words that are on the clipboard for it.
    copied: Option<(Wanted, String)>,
    _hearing: Task<()>,
}

impl Archives {
    pub(super) fn new(window: &Window, cx: &mut Context<Shell>) -> Self {
        let (asker, asks) = onyx_archive_ui::asker();
        Self {
            asker,
            waiting: Vec::new(),
            copied: None,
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
            .on_action(cx.listener(|shell, _: &LookInside, window, cx| {
                let file = shell.chosen(cx).filter(|items| items.count() == 1);
                if let Some(file) = file {
                    let file = file.first().clone();
                    shell.with_files(window, cx, |files, window, cx| {
                        files.look_inside(file, window, cx);
                    });
                }
            }))
    }

    /// Every chosen archive goes to its own folder.
    fn extract_chosen(&self, top: Top, cx: &mut Context<Self>) {
        let Some(items) = self.chosen(cx) else {
            return;
        };
        let makes = items.iter().filter_map(|archive| {
            let wanted = Wanted {
                archive: archive.clone(),
                choice: None,
                password: None,
                encoding: None,
            };
            Some(self.extracting(wanted, archive.parent()?, top))
        });
        if let Some(makes) = NonEmpty::from_items(makes) {
            self.make(makes, EXTRACT, cx);
        }
    }

    fn make(&self, makes: NonEmpty<Make>, verb: Verb, cx: &mut Context<Self>) {
        self.transfers.update(cx, |model, cx| {
            model.run(Request::Make { makes, verb }, cx);
        });
    }

    /// The user has chosen something in the tab of an archive.
    pub(super) fn on_archive_event(&mut self, event: &ArchiveEvent, cx: &mut Context<Self>) {
        match event {
            ArchiveEvent::ExtractWanted(wanted) => {
                if let Some(into) = wanted.archive.parent() {
                    let make = self.extracting(wanted.clone(), into, Top::AsNeeded);
                    self.make(NonEmpty::one(make), EXTRACT, cx);
                }
            }
            ArchiveEvent::CopyWanted(wanted) => {
                let chosen = wanted
                    .choice
                    .iter()
                    .flat_map(|choice| choice.chosen().iter());
                let names: Vec<_> = chosen.map(ToString::to_string).collect();
                let words = names.join("\n");
                // Other apps get the names, and Onyx knows by them that nothing else was
                // copied since.
                cx.write_to_clipboard(ClipboardItem::new_string(words.clone()));
                self.archives.copied = Some((wanted.clone(), words));
            }
            // The tabs have shown it already.
            ArchiveEvent::FileTaken(_) => {}
        }
    }

    /// Extracts what was copied in an archive last. Says whether that is on the clipboard.
    pub(super) fn paste_from_archive(&mut self, into: &AbsPath, cx: &mut Context<Self>) -> bool {
        let Some((wanted, words)) = &self.archives.copied else {
            return false;
        };
        let now = cx.read_from_clipboard().and_then(|item| item.text());
        if now.as_ref() != Some(words) {
            self.archives.copied = None;
            return false;
        }
        let make = self.extracting(wanted.clone(), into.clone(), Top::AsNeeded);
        self.make(NonEmpty::one(make), EXTRACT, cx);
        true
    }

    fn extracting(&self, wanted: Wanted, into: AbsPath, top: Top) -> Make {
        let asker = self.archives.asker.clone();
        let make = Make::new(wanted.archive.clone(), into, move |site| {
            let Wanted {
                archive,
                choice,
                password,
                encoding,
            } = &wanted;
            let source = Source {
                archive,
                password: password.as_ref(),
                encoding: *encoding,
            };
            let take = choice.as_ref().map_or(Take::All(top), Take::Only);
            let (finished, workshop) = (site.folder().clone(), site.workshop().clone());
            let room = Room {
                finished: &finished,
                workshop: &workshop,
            };
            let mut watch = Watch {
                site,
                asker: &asker,
                archive,
            };
            extract(source, take, room, &mut watch).map_err(|error| error.to_string())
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
        self.make(NonEmpty::one(make), COMPRESS, cx);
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
