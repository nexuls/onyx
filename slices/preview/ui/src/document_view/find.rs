//! Finds words in all pages, beginning with the one in sight.
//!
//! Pages are read one after the other, so the first places are there at once also in a long
//! document. The text of each page is kept while the field is open, for the next word.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, Focusable as _, SharedString, Subscription};
use gpui_kit::{Task, Window};
use onyx_preview::find_in;

use super::DocumentView;
use super::choice::Spot;

/// Nothing is searched while somebody still types.
const REST: Duration = Duration::from_millis(150);

pub(super) struct Find {
    pub(super) input: Entity<InputState>,
    /// What was searched last.
    wanted: SharedString,
    /// In the order of the document.
    hits: Vec<Hit>,
    /// The beginning of the one that was shown last.
    current: Option<Spot>,
    /// It has no words yet, and is shown when they are there.
    awaited: Option<Spot>,
    texts: BTreeMap<usize, Arc<str>>,
    /// Set until all pages were read.
    searching: Option<Task<()>>,
    _events: Subscription,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Hit {
    page: usize,
    letters: Range<usize>,
}

impl Hit {
    const fn spot(&self) -> Spot {
        Spot {
            page: self.page,
            letter: self.letters.start,
        }
    }
}

/// Which place comes next.
#[derive(Clone, Copy)]
pub(super) enum Towards {
    End,
    Start,
}

impl Find {
    pub(super) fn focus(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }

    pub(super) fn awaited_page(&self) -> Option<usize> {
        self.awaited.map(|spot| spot.page)
    }

    /// The places on a page, and whether it is the one that is shown.
    pub(super) fn on(&self, page: usize) -> impl Iterator<Item = (Range<usize>, bool)> {
        let start = self.hits.partition_point(|hit| hit.page < page);
        let hits = self.hits.iter().skip(start);
        hits.take_while(move |hit| hit.page == page)
            .map(|hit| (hit.letters.clone(), self.current == Some(hit.spot())))
    }

    /// What there is to say about the search.
    pub(super) fn words(&self, cx: &App) -> SharedString {
        let count = self.hits.len();
        let more = if self.searching.is_some() { "…" } else { "" };
        let position = self.current.and_then(|current| {
            let found = self.hits.binary_search_by_key(&current, Hit::spot);
            found.ok()
        });
        match position {
            Some(position) => format!("{} of {count}{more}", position + 1).into(),
            None if self.searching.is_some() => "Searching…".into(),
            None if self.input.read(cx).value().trim().is_empty() => "".into(),
            None => "Not found".into(),
        }
    }

    #[cfg(test)]
    pub(super) const fn is_searching(&self) -> bool {
        self.searching.is_some()
    }

    pub(super) const fn has_hits(&self) -> bool {
        !self.hits.is_empty()
    }

    fn add(&mut self, page: usize, found: Vec<Range<usize>>) {
        let at = self.hits.partition_point(|hit| hit.page < page);
        let new = found.into_iter().map(|letters| Hit { page, letters });
        self.hits.splice(at..at, new);
    }

    /// The one after the current one, or before it. After the last comes the first.
    fn next(&self, towards: Towards) -> Option<Spot> {
        let current = self.current?;
        let at = match towards {
            Towards::End => self.hits.partition_point(|hit| hit.spot() <= current),
            Towards::Start => {
                let before = self.hits.partition_point(|hit| hit.spot() < current);
                before.checked_sub(1).unwrap_or(self.hits.len() - 1)
            }
        };
        self.hits.get(at).or(self.hits.first()).map(Hit::spot)
    }
}

impl DocumentView {
    pub(crate) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(find) = &self.find {
            window.focus(&find.focus(cx), cx);
            return;
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Find in the document"));
        window.focus(&input.focus_handle(cx), cx);
        let events = cx.subscribe(&input, |view, _, event, cx| match event {
            InputEvent::Change => {
                // Enter reports the same words once more.
                let is_new = |find: &Find| find.input.read(cx).value() != find.wanted;
                if view.find.as_ref().is_some_and(is_new) {
                    view.search(cx);
                }
            }
            InputEvent::PressEnter { shift: true, .. } => view.find_next(Towards::Start, cx),
            InputEvent::PressEnter { .. } => view.find_next(Towards::End, cx),
            InputEvent::Focus | InputEvent::Blur => {}
        });
        self.find = Some(Find {
            input,
            wanted: SharedString::default(),
            hits: Vec::new(),
            current: None,
            awaited: None,
            texts: BTreeMap::new(),
            searching: None,
            _events: events,
        });
        cx.notify();
    }

    /// Begins again, with what is in the field now.
    pub(super) fn search(&mut self, cx: &mut Context<Self>) {
        let (first, count) = (self.current(), self.count());
        let Some(find) = &mut self.find else {
            return;
        };
        find.hits.clear();
        (find.current, find.awaited, find.searching) = (None, None, None);
        cx.notify();
        let wanted = find.input.read(cx).value();
        find.wanted = wanted.clone();
        if wanted.trim().is_empty() {
            return;
        }
        find.searching = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(REST).await;
            for page in (first..count).chain(0..first) {
                let Ok(text) = view.update(cx, |view: &mut Self, _| view.text_of(page)) else {
                    return;
                };
                let text = match text {
                    Ok(text) => text,
                    Err(coming) => match coming.recv().await {
                        Ok(Ok(words)) => words.all().into(),
                        // The others may still have it.
                        Ok(Err(_)) => continue,
                        Err(_) => break,
                    },
                };
                let (looked, wanted) = (Arc::clone(&text), wanted.clone());
                let found = cx.background_spawn(async move { find_in(&looked, &wanted) });
                let found = found.await;
                let _ = view.update(cx, |view, cx| view.take_found(page, text, found, cx));
            }
            let _ = view.update(cx, |view, cx| {
                if let Some(find) = &mut view.find {
                    find.searching = None;
                }
                cx.notify();
            });
        }));
    }

    /// The text of a page, or whoever brings it.
    fn text_of(
        &self,
        page: usize,
    ) -> Result<
        Arc<str>,
        async_channel::Receiver<Result<onyx_preview::Words, onyx_preview::PreviewError>>,
    > {
        let kept = self.find.as_ref().and_then(|find| find.texts.get(&page));
        kept.cloned().ok_or_else(|| self.document.words(page))
    }

    fn take_found(
        &mut self,
        page: usize,
        text: Arc<str>,
        found: Vec<Range<usize>>,
        cx: &mut Context<Self>,
    ) {
        let Some(find) = &mut self.find else {
            return;
        };
        find.texts.insert(page, text);
        if found.is_empty() {
            return;
        }
        find.add(page, found);
        if find.current.is_none() {
            let first = find.hits.first().map(Hit::spot);
            self.show_hit(first, cx);
        }
        cx.notify();
    }

    pub(super) fn find_next(&mut self, towards: Towards, cx: &mut Context<Self>) {
        let next = self.find.as_ref().and_then(|find| find.next(towards));
        self.show_hit(next, cx);
    }

    fn show_hit(&mut self, hit: Option<Spot>, cx: &mut Context<Self>) {
        let (Some(find), Some(hit)) = (&mut self.find, hit) else {
            return;
        };
        (find.current, find.awaited) = (Some(hit), Some(hit));
        if self.words(hit.page).is_some() {
            self.reveal_awaited(hit.page);
        } else {
            self.go_to_page(hit.page, cx);
            self.read_words(hit.page, cx);
        }
        cx.notify();
    }

    /// The words of this page are there, and say where the place is.
    pub(super) fn reveal_awaited(&mut self, page: usize) {
        let Some(find) = &mut self.find else {
            return;
        };
        let Some(spot) = find.awaited.take_if(|spot| spot.page == page) else {
            return;
        };
        let letters = find.hits.iter().find(|hit| hit.spot() == spot);
        let letters = letters.map(|hit| hit.letters.clone());
        let area = letters
            .zip(self.words(page))
            .and_then(|(letters, words)| words.lines(letters).first().copied());
        if let Some(area) = area {
            self.reveal(page, area);
        }
    }
}
