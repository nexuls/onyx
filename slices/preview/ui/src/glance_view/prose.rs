//! Texts of Word and Writer, which are read here. `LibreOffice` can also show them as pages.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Task};
use onyx_core::{AbsPath, Category};
use onyx_preview::{Pages, PreviewError, Prose, Unreadable};

use super::{GlanceView, Shown, icon, sentence};
use crate::prose_view::ProseView;

/// Only very long ones take so much time.
const PATIENCE: Duration = Duration::from_millis(600);

impl GlanceView {
    /// The text of an office program on screen, if there is one.
    pub(crate) const fn prose(&self) -> Option<&Entity<ProseView>> {
        match &self.shown {
            Shown::Prose(prose) => Some(prose),
            Shown::Nothing
            | Shown::Waiting(_)
            | Shown::Picture(_)
            | Shown::Document(_)
            | Shown::Locked(_)
            | Shown::Office(_)
            | Shown::Table(_)
            | Shown::Text(_)
            | Shown::Folder(_)
            | Shown::Bytes(_)
            | Shown::Icon { .. } => None,
        }
    }

    pub(super) fn read_prose(path: AbsPath, pages: Pages, cx: &Context<Self>) -> Task<()> {
        let answer = Prose::open(path.clone());
        let named = path.clone();
        let waiting = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(PATIENCE).await;
            let _ = view.update(cx, |view: &mut Self, cx| {
                let shown = view.prose();
                if shown.is_none_or(|prose| *prose.read(cx).path() != named) {
                    let words = "Reading the text…".into();
                    view.replace(icon(&named, Category::Document)(Some(words)), cx);
                }
            });
        });
        cx.spawn(async move |view, cx| {
            // Given up together with this.
            let _waiting = waiting;
            let answer = answer.recv().await;
            let _ = view.update(cx, |view: &mut Self, cx| match answer {
                Ok(Ok(prose)) => view.show_prose(path, pages, prose, cx),
                // It forgives more than we do. But not that there is a password.
                Ok(Err(error)) if pages != Pages::NoProgram && !is_locked(&error) => {
                    log::info!("a text is shown as pages: {error}");
                    view.show_office(path, pages, cx);
                }
                Ok(Err(error)) => {
                    let reason = sentence(&error.to_string());
                    view.settle(icon(&path, Category::Document)(Some(reason)), cx);
                }
                Err(_) => view.settle(icon(&path, Category::Document)(None), cx),
            });
        })
    }

    fn show_prose(&mut self, path: AbsPath, pages: Pages, prose: Prose, cx: &mut Context<Self>) {
        let before = self.prose().cloned();
        let before = before.filter(|before| *before.read(cx).path() == path);
        if let Some(before) = before {
            before.update(cx, |view, cx| view.renew(pages, prose, cx));
            self.coming = None;
            return cx.notify();
        }
        let glance = cx.weak_entity();
        let view = cx.new(|cx| ProseView::new(path, pages, prose, glance, cx));
        self.settle(Shown::Prose(view), cx);
    }
}

pub(super) const fn is_locked(error: &PreviewError) -> bool {
    matches!(error, PreviewError::Unreadable(Unreadable::Locked))
}
