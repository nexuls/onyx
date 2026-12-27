//! Finds words in the whole text, beginning with what is in sight.

use std::ops::Range;
use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::text::RangeHighlight;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Focusable as _, SharedString, Subscription, Task, Window};
use onyx_preview::find_in;

use super::ProseView;

/// Nothing is searched while somebody still types.
const REST: Duration = Duration::from_millis(150);

pub(super) struct Find {
    pub(super) input: Entity<InputState>,
    /// What was searched last.
    wanted: SharedString,
    /// Bytes of the text on screen.
    hits: Vec<Range<usize>>,
    /// The number of the one that was shown last.
    current: Option<usize>,
    searching: Option<Task<()>>,
    /// The text was replaced, and is searched again when it is on screen.
    pub(super) is_outdated: bool,
    _events: Subscription,
}

/// Which place comes next.
#[derive(Clone, Copy)]
pub(super) enum Towards {
    End,
    Start,
}

impl Find {
    pub(super) const fn has_hits(&self) -> bool {
        !self.hits.is_empty()
    }

    pub(super) fn words(&self, cx: &App) -> SharedString {
        let count = self.hits.len();
        if self.searching.is_some() {
            "Searching…".into()
        } else if self.input.read(cx).value().trim().is_empty() {
            "".into()
        } else if count == 0 {
            "Not found".into()
        } else {
            let current = self.current.map_or(0, |current| current + 1);
            format!("{current} of {count}").into()
        }
    }
}

impl ProseView {
    /// Whether letters go into the field for finding.
    pub(crate) fn is_typing(&self, window: &Window, cx: &App) -> bool {
        let find = self.find.as_ref();
        find.is_some_and(|find| find.input.focus_handle(cx).is_focused(window))
    }

    pub(crate) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(find) = &self.find {
            window.focus(&find.input.focus_handle(cx), cx);
            return;
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Find in the text"));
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
            searching: None,
            is_outdated: false,
            _events: events,
        });
        cx.notify();
    }

    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find = None;
        self.mark(cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The text on screen is another one now.
    pub(super) fn search_again(&mut self, cx: &mut Context<Self>) {
        if self.find.as_ref().is_some_and(|find| find.is_outdated) {
            self.search(cx);
        }
    }

    /// Begins again, with what is in the field and on screen now.
    fn search(&mut self, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else {
            return;
        };
        find.hits.clear();
        (find.current, find.searching, find.is_outdated) = (None, None, false);
        let words = find.input.read(cx).value();
        find.wanted = words.clone();
        if !words.trim().is_empty() {
            let text = self.page.read(cx).rendered_text();
            find.searching = Some(cx.spawn(async move |view, cx| {
                cx.background_executor().timer(REST).await;
                let found = cx.background_spawn(async move {
                    let text = text.as_str();
                    in_bytes(text, &find_in(text, &words))
                });
                let found = found.await;
                let _ = view.update(cx, |view: &mut Self, cx| view.take_found(found, cx));
            }));
        }
        self.mark(cx);
        cx.notify();
    }

    fn take_found(&mut self, found: Vec<Range<usize>>, cx: &mut Context<Self>) {
        if let Some(find) = &mut self.find {
            find.searching = None;
            find.current = (!found.is_empty()).then_some(0);
            find.hits = found;
        }
        self.show_hit(cx);
    }

    pub(super) fn find_next(&mut self, towards: Towards, cx: &mut Context<Self>) {
        if let Some(find) = &mut self.find
            && let Some(current) = find.current
        {
            let count = find.hits.len();
            // After the last comes the first.
            find.current = Some(match towards {
                Towards::End => (current + 1) % count,
                Towards::Start => (current + count - 1) % count,
            });
            self.show_hit(cx);
        }
    }

    fn show_hit(&self, cx: &mut Context<Self>) {
        self.mark(cx);
        let find = self.find.as_ref();
        let hit = find.and_then(|find| find.hits.get(find.current?).cloned());
        if let Some(hit) = hit {
            self.page.update(cx, |page, cx| {
                if let Err(error) = page.reveal_range(hit, cx) {
                    log::info!("a place was not found: {error}");
                }
            });
        }
        cx.notify();
    }

    /// Lets the text show what was found.
    fn mark(&self, cx: &mut Context<Self>) {
        let theme = cx.theme();
        let (usual, strong) = (theme.selection, theme.primary);
        let on_strong = theme.primary_foreground;
        let find = self.find.iter();
        let marks = find.flat_map(|find| {
            let hits = find.hits.iter().enumerate();
            hits.map(|(number, hit)| {
                if find.current == Some(number) {
                    RangeHighlight::new(hit.clone(), strong).with_foreground(on_strong)
                } else {
                    RangeHighlight::new(hit.clone(), usual)
                }
            })
        });
        let marks: Vec<_> = marks.collect();
        self.page.update(cx, |page, cx| {
            // The text may have been replaced while it was searched.
            if let Err(error) = page.set_range_highlights(marks, cx) {
                log::info!("what was found is not marked: {error}");
            }
        });
    }
}

/// From numbers of letters, in rising order, to numbers of bytes.
fn in_bytes(text: &str, found: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut starts = text.char_indices().map(|(at, _)| at).chain([text.len()]);
    let mut passed = 0;
    let mut at = |letter: usize| {
        let start = starts.nth(letter - passed);
        passed = letter + 1;
        start.unwrap_or(text.len())
    };
    let mut bytes: Vec<Range<usize>> = Vec::with_capacity(found.len());
    let mut last = None;
    for letters in found {
        // One place may begin where the last one ends.
        let start = match last {
            Some((end, byte)) if end == letters.start => byte,
            _ => at(letters.start),
        };
        let end = at(letters.end);
        last = Some((letters.end, end));
        bytes.push(start..end);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_found_among_longer_letters() {
        let text = "äbäb b";
        let found = in_bytes(text, &find_in(text, "b"));
        let words: Vec<_> = found.iter().map(|it| &text[it.clone()]).collect();
        assert_eq!(words, ["b"; 3]);
        assert_eq!(in_bytes(text, &find_in(text, "ÄB")), [0..3, 3..6]);
    }
}
