//! Copies, cuts and pastes files. The system may take its time to answer, so
//! every call happens elsewhere.

use std::sync::Arc;

use gpui_kit::{AppContext as _, Context};
use onyx_core::{AbsPath, NonEmpty};
use onyx_transfer::{FileClip, Intent, Request};

use super::TransferModel;
use super::jobs::Purpose;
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
        let clipboard = Arc::clone(&self.clipboard);
        let read = cx.background_spawn(async move { clipboard.read() });
        cx.spawn(async move |model, cx| {
            let clip = read.await;
            let _ = model.update(cx, |model, cx| model.bring(clip, into, cx));
        })
        .detach();
    }

    fn bring(&mut self, clip: Option<FileClip>, into: AbsPath, cx: &mut Context<Self>) {
        let Some(clip) = clip else {
            return self.notify(
                Notice {
                    title: "There are no files on the clipboard".into(),
                    lines: Vec::new(),
                    trouble: false,
                    offer: None,
                },
                cx,
            );
        };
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
        };
        self.start(request, title, purpose, cx);
    }

    /// Files that were cut are pasted only once.
    pub(super) fn forget_cut(&self, clip: FileClip, cx: &Context<Self>) {
        let clipboard = Arc::clone(&self.clipboard);
        cx.background_spawn(async move { clipboard.moved(&clip) })
            .detach();
    }
}
