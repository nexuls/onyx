//! Files that come from the clipboard or from the hand of the user. The system may
//! take its time to answer, so every call happens elsewhere.

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{AppContext as _, Context};
use onyx_core::{AbsPath, NonEmpty};
use onyx_transfer::{Dragging, FileClip, Intent, Request, Settings, intent_for};
use onyx_ui::{ActiveSettings as _, FileDrop, Wish};

use super::jobs::Purpose;
use super::{Ask, Subject, TransferModel};
use crate::notice::{Kind, Notice};
use crate::titles::Title;

impl TransferModel {
    /// Puts files on the clipboard, for Onyx and for other apps.
    pub fn put_on_clipboard(
        &mut self,
        items: NonEmpty<AbsPath>,
        intent: Intent,
        cx: &mut Context<Self>,
    ) {
        let cut = match intent {
            Intent::Copy => HashSet::new(),
            Intent::Move => items.iter().cloned().collect(),
        };
        self.show_cut(cut, cx);
        let clipboard = Arc::clone(&self.clipboard);
        let clip = FileClip { intent, items };
        let written = cx.background_spawn(async move { clipboard.write(&clip) });
        cx.spawn(async move |model, cx| {
            if let Err(error) = written.await {
                let title = "Other apps cannot paste these files";
                let notice = Notice::trouble(title, format!("In Onyx they can. {error}."));
                // Fails when the window has closed.
                let _ = model.update(cx, |model, cx| model.notify(notice, cx));
            }
        })
        .detach();
    }

    /// Puts the files of the clipboard into a folder.
    pub fn paste(&mut self, into: AbsPath, cx: &mut Context<Self>) {
        self.with_clipboard(cx, |model, clip, cx| model.bring(clip, into, cx));
    }

    /// Puts links to the files of the clipboard into a folder. Files that were cut
    /// stay where they are, and can still be pasted.
    pub fn paste_links(&mut self, into: AbsPath, cx: &mut Context<Self>) {
        self.with_clipboard(cx, |model, FileClip { items, .. }, cx| {
            model.run(Request::Link { items, into }, cx);
        });
    }

    fn with_clipboard(
        &self,
        cx: &mut Context<Self>,
        run: impl FnOnce(&mut Self, FileClip, &mut Context<Self>) + 'static,
    ) {
        let clipboard = Arc::clone(&self.clipboard);
        let read = cx.background_spawn(async move { clipboard.read() });
        cx.spawn(async move |model, cx| {
            let clip = read.await;
            let _ = model.update(cx, |model, cx| match clip {
                Some(clip) => run(model, clip, cx),
                None => model.notify(
                    Notice {
                        title: "There are no files on the clipboard".into(),
                        lines: Vec::new(),
                        trouble: false,
                        offer: None,
                    },
                    cx,
                ),
            });
        })
        .detach();
    }

    fn bring(&mut self, clip: FileClip, into: AbsPath, cx: &mut Context<Self>) {
        let items = clip.items.clone();
        let (request, cut) = match clip.intent {
            Intent::Copy => (Request::Copy { items, into }, None),
            Intent::Move => (Request::Move { items, into }, Some(clip)),
        };
        let title = Title::of(&request);
        let purpose = Purpose::New {
            kind: Kind::Other,
            makes: false,
            cut,
            discard: None,
        };
        self.start(request, title, purpose, cx);
    }

    /// Moves or copies files that were dropped on a folder.
    pub fn drop_files(&mut self, files: FileDrop, into: AbsPath, cx: &mut Context<Self>) {
        let FileDrop { items, wish } = files;
        let intent = match wish {
            Wish::Copy => Intent::Copy,
            Wish::Move => Intent::Move,
            Wish::Usual => return Self::ask_the_drives(items, into, cx),
        };
        self.put(items, into, intent, cx);
    }

    fn ask_the_drives(items: NonEmpty<AbsPath>, into: AbsPath, cx: &mut Context<Self>) {
        // A thread of its own, because a drive that is gone may never answer.
        let (sender, answer) = async_channel::bounded(1);
        let thread = std::thread::Builder::new().name("dropped files".into());
        let asked = thread.spawn(move || {
            let intent = intent_for(&items, &into);
            // Fails when the window has closed.
            let _ = sender.send_blocking((items, into, intent));
        });
        if let Err(error) = asked {
            log::error!("the dropped files stay where they are: {error}");
        }
        cx.spawn(async move |model, cx| {
            if let Ok((items, into, intent)) = answer.recv().await {
                let _ = model.update(cx, |model, cx| {
                    let dragging = match intent {
                        Intent::Copy => Dragging::Copy,
                        Intent::Move => cx.settings::<Settings>().dragging,
                    };
                    match dragging {
                        Dragging::Move => model.put(items, into, Intent::Move, cx),
                        Dragging::Copy => model.put(items, into, Intent::Copy, cx),
                        Dragging::Ask => model.ask(Subject::Dropped { items, into }, cx),
                    }
                });
            }
        })
        .detach();
    }

    /// Answers the question about files that were dropped.
    pub(crate) fn bring_dropped(&mut self, intent: Intent, cx: &mut Context<Self>) {
        let dropped = |ask: &mut Ask| matches!(ask.subject, Subject::Dropped { .. });
        if let Some(Subject::Dropped { items, into }) =
            self.asks.pop_front_if(dropped).map(|ask| ask.subject)
        {
            self.put(items, into, intent, cx);
        }
        cx.notify();
    }

    fn put(
        &mut self,
        items: NonEmpty<AbsPath>,
        into: AbsPath,
        intent: Intent,
        cx: &mut Context<Self>,
    ) {
        let request = match intent {
            Intent::Copy => Request::Copy { items, into },
            Intent::Move => Request::Move { items, into },
        };
        self.run(request, cx);
    }

    /// The files that wait to be pasted elsewhere. The same `Rc` as before means
    /// that nothing has changed.
    #[must_use]
    pub const fn cut(&self) -> &Rc<HashSet<AbsPath>> {
        &self.cut
    }

    fn show_cut(&mut self, cut: HashSet<AbsPath>, cx: &mut Context<Self>) {
        if *self.cut != cut {
            self.cut = Rc::new(cut);
            cx.notify();
        }
    }

    /// Looks whether another app has put something else on the clipboard, which
    /// nobody is told about. Files that were cut are then as before.
    pub fn check_cut(&self, cx: &mut Context<Self>) {
        if self.cut.is_empty() {
            return;
        }
        let (asked, clipboard) = (Rc::clone(&self.cut), Arc::clone(&self.clipboard));
        let read = cx.background_spawn(async move { clipboard.read() });
        cx.spawn(async move |model, cx| {
            let still = read.await.is_some_and(|clip| {
                clip.intent == Intent::Move && clip.items.iter().all(|item| asked.contains(item))
            });
            // Fails when the window has closed.
            let _ = model.update(cx, |model, cx| {
                // Something else may have been cut in the meantime.
                if !still && Rc::ptr_eq(&model.cut, &asked) {
                    model.show_cut(HashSet::new(), cx);
                }
            });
        })
        .detach();
    }

    /// Files that were cut are pasted only once.
    pub(super) fn forget_cut(&mut self, clip: FileClip, cx: &mut Context<Self>) {
        if clip.items.iter().all(|item| self.cut.contains(item)) {
            self.show_cut(HashSet::new(), cx);
        }
        let clipboard = Arc::clone(&self.clipboard);
        cx.background_spawn(async move { clipboard.moved(&clip) })
            .detach();
    }
}
