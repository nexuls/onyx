//! Takes a single file out, so that it can be looked at. The copy is gone with the view.

use std::ops::ControlFlow;
use std::sync::Arc;

use async_channel::{Receiver, Sender};
use gpui_kit::{Context, SharedString, Task, Window};
use onyx_archive::{
    Choice, Copies, Id, Password, ReadError, Source, Trouble, UnpackError, Watcher,
};
use onyx_core::{AbsPath, ByteSize};

use super::locked::Then;
use super::{ArchiveEvent, ArchiveView, Around, Wanted, sentence};

/// A file on its way. Dropping it gives it up.
pub(super) struct Taking {
    pub(super) name: SharedString,
    /// How much of the archive was read for it.
    pub(super) read: u64,
    _task: Task<()>,
}

enum Told {
    Read(u64),
    Done(Arc<Copies>, Result<AbsPath, UnpackError>, Vec<String>),
}

struct Notes {
    sender: Sender<Told>,
    read: u64,
    problems: Vec<String>,
}

impl Watcher for Notes {
    fn go_on(&self) -> ControlFlow<()> {
        if self.sender.is_closed() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn read(&mut self, bytes: u64, _: &AbsPath) {
        self.read += bytes;
        // The next one says it as well.
        let _ = self.sender.try_send(Told::Read(self.read));
    }

    fn problem(&mut self, words: String) {
        self.problems.push(words);
    }

    /// Nobody looks at a file of so many gigabytes. It can still be extracted.
    fn accepts(&mut self, _: ByteSize) -> bool {
        false
    }

    /// The view asks for it, and then begins again.
    fn password(&mut self, _: bool) -> Option<Password> {
        None
    }
}

fn take(wanted: Wanted, file: Choice, copies: Option<Arc<Copies>>) -> Receiver<Told> {
    let (sender, receiver) = async_channel::bounded(4);
    let thread = std::thread::Builder::new().name("file of an archive".into());
    let started = thread.spawn(move || {
        let copies = copies.map_or_else(|| Copies::new().map(Arc::new), Ok);
        let copies = match copies {
            Ok(copies) => copies,
            Err(error) => {
                log::error!("there is no room for temporary files: {error}");
                return;
            }
        };
        let source = Source {
            archive: &wanted.archive,
            password: wanted.password.as_ref(),
            encoding: wanted.encoding,
        };
        let mut notes = Notes {
            sender: sender.clone(),
            read: 0,
            problems: Vec::new(),
        };
        let result = copies.take(source, &file, &mut notes);
        // Fails when nobody waits for it any more.
        let _ = sender.send_blocking(Told::Done(copies, result, notes.problems));
    });
    if let Err(error) = started {
        log::error!("no file can be taken out: {error}");
    }
    receiver
}

impl ArchiveView {
    pub(super) fn take(&mut self, id: Id, window: &Window, cx: &mut Context<Self>) {
        if self.around == Around::Files {
            return;
        }
        if let Some(copy) = self.taken.get(&id) {
            cx.emit(ArchiveEvent::FileTaken(copy.clone()));
            return;
        }
        let Some(file) = self.tree.choose([id]) else {
            return;
        };
        let name = self.tree.get(id).name();
        let name = name.map_or_else(String::new, |name| name.display().to_string());
        let news = take(self.wanted(), file, self.copies.clone());
        let task = cx.spawn_in(window, async move |view, cx| {
            while let Ok(told) = news.recv().await {
                let went_on = view.update_in(cx, |view, window, cx| {
                    view.note_taking(id, told, window, cx);
                });
                if went_on.is_err() {
                    return;
                }
            }
            let _ = view.update(cx, |view, cx| {
                if view.taking.take().is_some() {
                    view.say("The file could not be opened.", true, cx);
                }
            });
        });
        self.note = None;
        self.taking = Some(Taking {
            name: name.into(),
            read: 0,
            _task: task,
        });
        cx.notify();
    }

    fn note_taking(&mut self, id: Id, told: Told, window: &mut Window, cx: &mut Context<Self>) {
        let (copies, result, problems) = match told {
            Told::Read(bytes) => {
                if let Some(taking) = &mut self.taking {
                    taking.read = bytes;
                }
                return cx.notify();
            }
            Told::Done(copies, result, problems) => (copies, result, problems),
        };
        self.copies = Some(copies);
        self.taking = None;
        match result {
            Ok(copy) => {
                self.taken.insert(id, copy.clone());
                cx.emit(ArchiveEvent::FileTaken(copy));
                cx.notify();
            }
            Err(UnpackError::Read(ReadError::Archive(
                trouble @ (Trouble::Locked | Trouble::WrongPassword),
            ))) => {
                // Whoever unpacks says only that it is locked, also after a wrong password.
                let again = trouble == Trouble::WrongPassword || self.password.is_some();
                self.ask(Then::Take(id), again, window, cx);
            }
            Err(error) => {
                let words = problems.first().cloned();
                let words = words.unwrap_or_else(|| error.to_string());
                self.say(sentence(&words), true, cx);
            }
        }
    }
}
