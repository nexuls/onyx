//! The words and links of the pages that are near.

use std::rc::Rc;

use gpui_kit::{Context, Task};
use onyx_preview::Words;

use super::DocumentView;
use super::find::Find;

/// So many pages before and after those in sight keep their words.
const NEAR: usize = 4;

pub(super) enum Text {
    /// Dropping it gives it up.
    Coming {
        _reading: Task<()>,
    },
    Here(Rc<Words>),
}

impl DocumentView {
    pub(super) fn words(&self, page: usize) -> Option<&Rc<Words>> {
        match self.texts.get(&page)? {
            Text::Here(words) => Some(words),
            Text::Coming { .. } => None,
        }
    }

    pub(super) fn read_words(&mut self, page: usize, cx: &Context<Self>) {
        if self.texts.contains_key(&page) {
            return;
        }
        let answer = self.document.words(page);
        let reading = cx.spawn(async move |view, cx| {
            // A page without words can still be looked at.
            let words = match answer.recv().await {
                Ok(Ok(words)) => words,
                Ok(Err(_)) | Err(_) => Words::default(),
            };
            let _ = view.update(cx, |view: &mut Self, cx| {
                view.texts.insert(page, Text::Here(Rc::new(words)));
                view.reveal_awaited(page);
                cx.notify();
            });
        });
        self.texts.insert(page, Text::Coming { _reading: reading });
    }

    /// Forgets the words that are far from the pages in sight, but not where the hand has
    /// begun to choose.
    pub(super) fn forget_words(&mut self) {
        let near = self.visible();
        let (first, last) = (near.start.saturating_sub(NEAR), near.end + NEAR);
        let awaited = self.find.as_ref().and_then(Find::awaited_page);
        self.texts
            .retain(|page, _| (first..last).contains(page) || awaited == Some(*page));
    }
}
