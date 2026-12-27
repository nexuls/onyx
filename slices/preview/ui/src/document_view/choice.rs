//! Chooses text with the hand, and copies it.

use std::cmp::Ordering;
use std::ops::Range;
use std::time::Duration;

use gpui_kit::{
    ClipboardItem, Context, CursorStyle, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels,
    Point, Task, Window,
};

use super::DocumentView;

/// One frame, while the hand waits beyond an edge.
const FRAME: Duration = Duration::from_millis(16);
/// The fastest it scrolls then, in pixels.
const FASTEST: f32 = 40.0;

/// A place between two letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Spot {
    pub(super) page: usize,
    pub(super) letter: usize,
}

/// The text between two places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Choice {
    /// Where it began.
    from: Spot,
    /// Where the hand is. It may be before the beginning.
    to: Spot,
}

/// The hand, while it pulls.
pub(super) struct Held {
    at: Point<Pixels>,
    _scrolling: Task<()>,
}

impl Choice {
    fn new(page: usize, letters: Range<usize>) -> Self {
        let spot = |letter| Spot { page, letter };
        Self {
            from: spot(letters.start),
            to: spot(letters.end),
        }
    }

    fn is_empty(self) -> bool {
        self.from == self.to
    }

    /// Both ends in their order.
    fn ends(self) -> (Spot, Spot) {
        (self.from.min(self.to), self.from.max(self.to))
    }

    /// The letters on a page that has this many of them.
    pub(super) fn on(self, page: usize, count: usize) -> Range<usize> {
        let (start, end) = self.ends();
        let first = match page.cmp(&start.page) {
            Ordering::Less => count,
            Ordering::Equal => start.letter.min(count),
            Ordering::Greater => 0,
        };
        let last = match page.cmp(&end.page) {
            Ordering::Less => count,
            Ordering::Equal => end.letter.min(count),
            Ordering::Greater => 0,
        };
        first..last.max(first)
    }
}

impl DocumentView {
    fn spot(&self, position: Point<Pixels>) -> Option<Spot> {
        let (page, point) = self.shelf.point(self.among_pages(position));
        let letter = self.words(page)?.between_letters_at(point);
        Some(Spot { page, letter })
    }

    fn is_text(&self, position: Point<Pixels>) -> bool {
        let (page, point) = self.shelf.point(self.among_pages(position));
        self.words(page).is_some_and(|it| it.is_text_at(point))
    }

    /// The one for choosing where there is something to choose.
    pub(super) const fn cursor(&self) -> CursorStyle {
        if self.held.is_some() || self.is_over_text {
            CursorStyle::IBeam
        } else {
            CursorStyle::Arrow
        }
    }

    pub(super) fn hover(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let is_over_text = self.is_text(event.position);
        if self.is_over_text != is_over_text {
            self.is_over_text = is_over_text;
            cx.notify();
        }
    }

    /// Two clicks choose a word, and three a line. With Shift the choice goes on.
    pub(super) fn press(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(spot) = self.spot(event.position) else {
            self.choice = None;
            return;
        };
        let words = self.words(spot.page).cloned().unwrap_or_default();
        self.choice = match (event.click_count, self.choice) {
            (2, _) => Some(Choice::new(spot.page, words.word_at(spot.letter))),
            (3.., _) => Some(Choice::new(spot.page, words.line_at(spot.letter))),
            (_, Some(before)) if event.modifiers.shift => Some(Choice { to: spot, ..before }),
            _ => Some(Choice {
                from: spot,
                to: spot,
            }),
        };
        if event.click_count == 1 {
            self.held = Some(Held {
                at: event.position,
                _scrolling: Self::scroll_beyond(cx),
            });
        }
    }

    pub(super) fn pull(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(held) = &mut self.held else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            // It was let go somewhere else.
            return self.let_go(cx);
        }
        held.at = event.position;
        self.choose_to_hand(cx);
    }

    pub(super) fn let_go(&mut self, cx: &mut Context<Self>) {
        self.held = None;
        self.choice = self.choice.filter(|choice| !choice.is_empty());
        cx.notify();
    }

    fn choose_to_hand(&mut self, cx: &mut Context<Self>) {
        let spot = self.held.as_ref().and_then(|held| self.spot(held.at));
        if let Some((choice, spot)) = self.choice.as_mut().zip(spot)
            && choice.to != spot
        {
            choice.to = spot;
            cx.notify();
        }
    }

    /// Goes on while the hand is above the pages or below them, also when it is still.
    fn scroll_beyond(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor().timer(FRAME).await;
                let goes_on = view.update(cx, |view: &mut Self, cx| {
                    let Some(held) = &view.held else {
                        return false;
                    };
                    let beyond = view.beyond(held.at);
                    if beyond != 0.0 {
                        let step = (beyond / 4.0).clamp(-FASTEST, FASTEST);
                        view.scroll_by((0.0, step), cx);
                        view.choose_to_hand(cx);
                    }
                    true
                });
                if !matches!(goes_on, Ok(true)) {
                    return;
                }
            }
        })
    }

    pub(super) fn choose_all(&mut self, cx: &mut Context<Self>) {
        self.choice = Some(Choice {
            from: Spot { page: 0, letter: 0 },
            to: Spot {
                page: self.count() - 1,
                letter: usize::MAX,
            },
        });
        cx.notify();
    }

    /// The words of pages that are far away have to be read first.
    pub(super) fn copy(&mut self, cx: &mut Context<Self>) {
        let Some(choice) = self.choice.filter(|choice| !choice.is_empty()) else {
            return;
        };
        let (start, end) = choice.ends();
        let pages = start.page..=end.page;
        let words: Vec<_> = pages
            .map(|page| {
                (
                    page,
                    self.words(page)
                        .cloned()
                        .ok_or_else(|| self.document.words(page)),
                )
            })
            .collect();
        // Goes on when the view is gone, since the user has asked for it.
        cx.spawn(async move |_, cx| {
            let mut texts = Vec::new();
            for (page, words) in words {
                let words = match words {
                    Ok(words) => words,
                    Err(coming) => match coming.recv().await {
                        Ok(Ok(words)) => words.into(),
                        Ok(Err(_)) | Err(_) => continue,
                    },
                };
                texts.push(words.text(choice.on(page, words.len())));
            }
            cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(texts.join("\n"))));
        })
        .detach();
    }

    #[cfg(test)]
    pub(super) fn chosen(&self) -> Option<String> {
        let choice = self.choice?;
        let page = choice.from.page;
        let words = self.words(page)?;
        Some(words.text(choice.on(page, words.len())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_goes_over_pages_in_both_directions() {
        let one = Spot { page: 1, letter: 7 };
        let other = Spot { page: 3, letter: 2 };
        for (from, to) in [(one, other), (other, one)] {
            let choice = Choice { from, to };
            let on = |page| choice.on(page, 10);
            assert_eq!([on(1), on(2), on(3)], [7..10, 0..10, 0..2]);
            assert!(on(0).is_empty() && on(4).is_empty());
        }
    }
}
