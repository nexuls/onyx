//! Reads documents, and asks for the password of those that have one.

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, Focusable as _, Task, Window};
use onyx_core::{AbsPath, Category};
use onyx_preview::{Document, PreviewError, Unreadable};

use super::{GlanceView, Shown, icon, sentence};
use crate::document_view::DocumentView;
use crate::locked_view::LockedView;
use crate::picture_view::PictureView;

impl GlanceView {
    /// The picture on screen, if there is one.
    pub(crate) const fn picture(&self) -> Option<&Entity<PictureView>> {
        match &self.shown {
            Shown::Picture(picture) => Some(picture),
            Shown::Nothing
            | Shown::Waiting(_)
            | Shown::Document(_)
            | Shown::Locked(_)
            | Shown::Office(_)
            | Shown::Table(_)
            | Shown::Prose(_)
            | Shown::Text(_)
            | Shown::Folder(_)
            | Shown::Bytes(_)
            | Shown::Icon { .. } => None,
        }
    }

    /// The document on screen, if there is one.
    pub(crate) const fn document(&self) -> Option<&Entity<DocumentView>> {
        match &self.shown {
            Shown::Document(document) => Some(document),
            Shown::Nothing
            | Shown::Waiting(_)
            | Shown::Picture(_)
            | Shown::Locked(_)
            | Shown::Office(_)
            | Shown::Table(_)
            | Shown::Prose(_)
            | Shown::Text(_)
            | Shown::Folder(_)
            | Shown::Bytes(_)
            | Shown::Icon { .. } => None,
        }
    }

    /// Whether what is shown goes up to the edges, and needs no space around it.
    #[must_use]
    pub const fn fills_all(&self) -> bool {
        self.document().is_some() || self.table().is_some() || self.prose().is_some()
    }

    /// Who takes the keys here, if anything does.
    pub(crate) fn keys(&self, cx: &App) -> Option<FocusHandle> {
        match &self.shown {
            Shown::Document(document) => Some(document.focus_handle(cx)),
            Shown::Locked(locked) => locked.read(cx).focus(cx),
            Shown::Prose(prose) => Some(prose.focus_handle(cx)),
            Shown::Table(table) => {
                let table = table.read(cx);
                table.is_drawn().then(|| table.focus_handle(cx))
            }
            Shown::Nothing
            | Shown::Waiting(_)
            | Shown::Picture(_)
            | Shown::Office(_)
            | Shown::Text(_)
            | Shown::Folder(_)
            | Shown::Bytes(_)
            | Shown::Icon { .. } => None,
        }
    }

    /// Whether letters go into a field here, so that none of them may be a command.
    #[must_use]
    pub fn is_typing(&self, window: &Window, cx: &App) -> bool {
        match &self.shown {
            Shown::Document(document) => document.read(cx).is_typing(window, cx),
            Shown::Table(table) => table.read(cx).is_typing(window, cx),
            Shown::Prose(prose) => prose.read(cx).is_typing(window, cx),
            Shown::Locked(locked) => {
                let focus = locked.read(cx).focus(cx);
                focus.is_some_and(|focus| focus.is_focused(window))
            }
            Shown::Nothing
            | Shown::Waiting(_)
            | Shown::Picture(_)
            | Shown::Office(_)
            | Shown::Text(_)
            | Shown::Folder(_)
            | Shown::Bytes(_)
            | Shown::Icon { .. } => false,
        }
    }

    pub(super) fn read_document(&self, path: AbsPath, cx: &Context<Self>) -> Task<()> {
        // The user has unlocked it here already.
        let before = self.document().map(|it| it.read(cx));
        let before = before.filter(|before| *before.path() == path);
        let password = before.map_or_else(String::new, |it| it.password().to_owned());
        let answer = Document::open(path.clone(), password.clone());
        cx.spawn(async move |view, cx| {
            let answer = answer.recv().await;
            let _ = view.update(cx, |view: &mut Self, cx| match answer {
                Ok(Ok(document)) => view.show_document(path, password, document, cx),
                Ok(Err(PreviewError::Unreadable(Unreadable::Locked))) => view.ask(path, cx),
                Ok(Err(error)) => {
                    let reason = sentence(&error.to_string());
                    view.settle(icon(&path, Category::Document)(Some(reason)), cx);
                }
                Err(_) => view.settle(icon(&path, Category::Document)(None), cx),
            });
        })
    }

    pub(crate) fn show_document(
        &mut self,
        path: AbsPath,
        password: String,
        document: Document,
        cx: &mut Context<Self>,
    ) {
        let before = self.document().cloned();
        let before = before.filter(|before| *before.read(cx).path() == path);
        if let Some(before) = before {
            before.update(cx, |view, cx| view.renew(document, cx));
            self.held_back = None;
            self.coming = None;
            cx.notify();
            return;
        }
        let view = cx.new(|cx| {
            let mut view = DocumentView::new(path, password, document, cx);
            if self.is_in_tab {
                view.settle_in_tab();
            }
            view
        });
        cx.subscribe(&view, |view, _, step, cx| view.follow_talk(*step, cx))
            .detach();
        self.settle(Shown::Document(view), cx);
    }

    fn ask(&mut self, path: AbsPath, cx: &mut Context<Self>) {
        let asks_already = matches!(&self.shown, Shown::Locked(before)
            if *before.read(cx).path() == path);
        if asks_already {
            // What was typed stays.
            self.coming = None;
            return cx.notify();
        }
        let glance = cx.weak_entity();
        let view = cx.new(|_| LockedView::new(path, glance));
        self.settle(Shown::Locked(view), cx);
    }
}
