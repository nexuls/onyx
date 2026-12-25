//! Looks for the colours of files that come into sight.
//!
//! This takes far longer than everything else about a diff. So the lines are shown
//! without colours first, and only files that somebody looks at get them.

use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::Context;
use gpui_kit::prelude::*;
use onyx_git::{FileDiff, Sheet};

use super::file::{Body, Coloring};
use super::{DiffView, State};

/// So many lines are handed over together. About what is in sight, so that the colours
/// of the first ones do not wait for others.
const TOGETHER: usize = 100;

impl DiffView {
    /// Starts with the colours of a file, unless that has happened before.
    pub(super) fn color(&mut self, file: usize, cx: &mut Context<Self>) {
        let State::Ready(page) = &mut self.state else {
            return;
        };
        let Some(part) = page.files.get_mut(file) else {
            return;
        };
        let Body::Lines(lines) = &mut part.body else {
            return;
        };
        if !matches!(lines.coloring, Coloring::NotYet) {
            return;
        }
        let (file, sheet) = (Arc::clone(&part.file), Arc::clone(&lines.sheet));
        let (sender, found) = async_channel::unbounded();
        let work = cx.background_spawn(async move {
            let mut some = Vec::with_capacity(TOGETHER);
            sheet.colors(&file.path, |colors| {
                some.push(colors);
                if some.len() < TOGETHER {
                    return ControlFlow::Continue(());
                }
                // Fails when nobody wants the colours any more.
                match sender.try_send(std::mem::take(&mut some)) {
                    Ok(()) => ControlFlow::Continue(()),
                    Err(_) => ControlFlow::Break(()),
                }
            });
            let _ = sender.try_send(some);
        });
        let (file, sheet) = (Arc::clone(&part.file), Arc::clone(&lines.sheet));
        lines.coloring = Coloring::Running(cx.spawn(async move |view, cx| {
            while let Ok(colors) = found.recv().await {
                let taken = view.update(cx, |view, cx| {
                    if let Some(lines) = view.lines_of(&file, &sheet) {
                        lines.colors.extend(colors.into_iter().map(Rc::new));
                        cx.notify();
                    }
                });
                if taken.is_err() {
                    return;
                }
            }
            work.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, _| {
                if let Some(lines) = view.lines_of(&file, &sheet) {
                    lines.coloring = Coloring::Done;
                }
            });
        }));
    }

    /// Whether nobody looks for colours at the moment. For pictures.
    #[must_use]
    pub fn is_colored(&self) -> bool {
        let State::Ready(page) = &self.state else {
            return true;
        };
        !page.files.iter().any(|part| match &part.body {
            Body::Lines(lines) => matches!(lines.coloring, Coloring::Running(_)),
            Body::Note | Body::Large(_) => false,
        })
    }

    /// The lines of a file, which may stand in another place by now.
    fn lines_of(
        &mut self,
        file: &Arc<FileDiff>,
        sheet: &Arc<Sheet>,
    ) -> Option<&mut super::file::Lines> {
        let State::Ready(page) = &mut self.state else {
            return None;
        };
        let mut parts = page.files.iter_mut();
        let part = parts.find(|part| Arc::ptr_eq(&part.file, file))?;
        match &mut part.body {
            Body::Lines(lines) if Arc::ptr_eq(&lines.sheet, sheet) => Some(lines),
            Body::Lines(_) | Body::Note | Body::Large(_) => None,
        }
    }
}
