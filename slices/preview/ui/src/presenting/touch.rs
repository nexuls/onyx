//! [`Touch`]: what a hand does on a slide, and what comes of it.
//!
//! The hand of the speaker and that of a guest with control go the same way, and both can be
//! on the slide at once. In the view of a guest nothing is drawn: the touch goes to the
//! speaker's computer, and comes back as ink when the audience has got it (TLK-09).

use gpui_kit::{Context, EventEmitter};
use onyx_preview::{Form, Hue, Mark, Shape, Spot, Tool, Width};

use super::Presentation;
use super::hand::Hand;
use super::shared::TalkNews;

/// What a hand holds that is pulled over a slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brush {
    /// Draws by hand.
    Pen(Hue, Width),
    /// Draws from where it began to where it is.
    Shape(Shape, Hue, Width),
    /// Takes away what it touches.
    Eraser,
}

/// What a hand does on the slide that is on.
#[derive(Clone, Debug, PartialEq)]
pub enum Touch {
    /// The laser is there, or on no place any more.
    Point(Option<Spot>),
    /// The hand goes down.
    Press(Brush, Spot),
    /// It goes on while it is down.
    Pull(Vec<Spot>, Form),
    /// It goes up.
    Lift,
    /// Words are written, or changed.
    Write {
        /// The upper left corner.
        at: Spot,
        /// Without any, those that were there are taken away.
        words: String,
        /// Their colour, unless they were there already.
        hue: Hue,
        /// The same for how large they are.
        width: Width,
        /// How long they are, in points.
        length: f32,
        /// They take the place of the words that begin there.
        instead: Option<Spot>,
    },
    /// Takes back the last step on the slide.
    Undo,
    /// Does it again.
    Redo,
    /// Takes away everything on the slide.
    Clear,
    /// The same on all slides.
    ClearAll,
}

impl EventEmitter<Touch> for Presentation {}

/// With so much on a slide, guests draw nothing more there. A hand needs minutes for it without
/// a rest, but a program only seconds, and everybody has to paint it each time.
const MOST_ON_SLIDE: usize = 25_000;
/// The same for all slides, which everybody has to remember.
const MOST_ON_ALL: usize = 150_000;

/// Whose hand it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Whose {
    Speaker,
    Guest,
}

/// The hands of others on the slide.
#[derive(Default)]
pub(super) struct Others {
    /// Only its laser, and only in the view of a guest.
    pub(super) speaker: Hand,
    /// That of the guest who has control. In the view of a guest it is a laser as well.
    pub(super) guest: Hand,
    /// In the view of a guest, the slide that the lasers are on.
    pub(super) slide: usize,
}

impl Presentation {
    /// Whoever looks at this does something on the slide.
    pub(super) fn touch(&mut self, touch: Touch, cx: &mut Context<Self>) {
        self.touch_on(self.slide(), touch, cx);
    }

    /// The same on a slide that may not be the one that is on any more. A guest can only do
    /// something on the one that all see.
    pub(super) fn touch_on(&mut self, slide: usize, touch: Touch, cx: &mut Context<Self>) {
        if !self.role.is_guest() {
            return self.apply(Whose::Speaker, slide, touch, cx);
        }
        if self.role.may_draw() && slide == self.slide() {
            self.hand.reach_out(&touch);
            cx.emit(touch);
            cx.notify();
        }
    }

    /// Does on a slide what a hand does.
    pub(super) fn apply(
        &mut self,
        whose: Whose,
        slide: usize,
        touch: Touch,
        cx: &mut Context<Self>,
    ) {
        let Some(&page) = self.deck.pages().get(slide) else {
            return;
        };
        let reach = self.reach(slide);
        // That of a guest comes from another computer.
        let on_page = |spot: Spot| Spot {
            x: spot.x.clamp(0.0, page.width),
            y: spot.y.clamp(0.0, page.height),
        };
        if whose == Whose::Guest && self.is_full(slide) {
            // What they have begun stays, and they can still take away.
            match touch {
                Touch::Press(Brush::Pen(..) | Brush::Shape(..), _) | Touch::Write { .. } => {
                    return;
                }
                Touch::Pull(..) | Touch::Lift if !self.others.guest.is_busy() => return,
                Touch::Pull(..) if self.others.guest.draft(slide).is_some() => {
                    return self.rest_guest(cx);
                }
                Touch::Point(_)
                | Touch::Press(Brush::Eraser, _)
                | Touch::Pull(..)
                | Touch::Lift
                | Touch::Undo
                | Touch::Redo
                | Touch::Clear
                | Touch::ClearAll => {}
            }
        }
        let hand = match whose {
            Whose::Speaker => &mut self.hand,
            Whose::Guest => &mut self.others.guest,
        };
        match touch {
            Touch::Point(at) => {
                hand.tool = Tool::Laser;
                hand.point(at.map(on_page), cx.background_executor().now());
            }
            Touch::Press(brush, at) => {
                hand.press((slide, page), brush, on_page(at), reach, &mut self.ink);
            }
            Touch::Pull(to, form) => {
                for to in to {
                    hand.pull(slide, on_page(to), form, reach, &mut self.ink);
                }
            }
            Touch::Lift => hand.lift(&mut self.ink),
            Touch::Write {
                at,
                words,
                hue,
                width,
                length,
                instead,
            } => {
                let old = instead.and_then(|it| self.ink.words_from(slide, it));
                let (at, hue, height) = match old.as_deref() {
                    Some(&Mark::Text {
                        at, hue, height, ..
                    }) => (at, hue, height),
                    Some(Mark::Stroke { .. } | Mark::Shape { .. }) | None => {
                        (on_page(at), hue, width.letters(page))
                    }
                };
                let mark = Mark::Text {
                    at,
                    words,
                    hue,
                    height,
                    length: length.clamp(0.0, page.width * 4.0),
                };
                match &old {
                    Some(old) => self.ink.replace(slide, old, mark),
                    None => self.ink.add(slide, mark),
                }
            }
            Touch::Undo => self.ink.undo(slide),
            Touch::Redo => self.ink.redo(slide),
            Touch::Clear => self.ink.clear(slide),
            Touch::ClearAll => self.ink.clear_all(),
        }
        Self::drew(cx);
    }

    fn is_full(&self, slide: usize) -> bool {
        let draft = self.others.guest.draft(slide).map_or(0, Mark::weight);
        draft + self.ink.weight_on(slide) > MOST_ON_SLIDE || self.ink.weight() > MOST_ON_ALL
    }

    /// The hand of the guest is gone, or the slide under it. What it has begun is finished.
    pub(super) fn rest_guest(&mut self, cx: &mut Context<Self>) {
        std::mem::take(&mut self.others.guest).lift(&mut self.ink);
        Self::drew(cx);
    }

    /// What is on a slide looks different now.
    pub(super) fn drew(cx: &mut Context<Self>) {
        cx.emit(TalkNews::Drawn);
        cx.notify();
    }
}
