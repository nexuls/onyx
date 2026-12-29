//! What the speaker does on a slide with the tool in the hand: point, draw and erase.
//!
//! It is a part of the talk and not of a window, since both views show it.

use gpui_kit::{BorrowAppContext as _, Context, Global};
use onyx_preview::{Desk, Form, Mark, Pen, Spot, Strip, Tool};

use super::Presentation;
use super::laser::Trail;
use super::windows::Part;

/// How far the eraser reaches, as a part of the shorter side of a slide.
const REACH: f32 = 0.02;

/// What the hand holds and does.
#[derive(Default)]
pub(super) struct Hand {
    pub(super) tool: Tool,
    /// Where the pointer is, for the tools that are drawn in its place.
    pub(super) at: Option<Spot>,
    pub(super) trail: Trail,
    pull: Option<Pull>,
}

/// The button is held down.
enum Pull {
    /// The mark is not finished yet. It is on this slide.
    Draws(usize, Mark),
    /// From here on.
    Erases(Spot),
}

impl Hand {
    /// What is being drawn on a slide.
    pub(super) fn draft(&self, slide: usize) -> Option<&Mark> {
        match &self.pull {
            Some(Pull::Draws(on, mark)) if *on == slide => Some(mark),
            Some(Pull::Draws(..) | Pull::Erases(_)) | None => None,
        }
    }

    pub(super) const fn is_busy(&self) -> bool {
        self.pull.is_some()
    }
}

/// The choices of the last talk, until Onyx is closed.
#[derive(Default)]
struct LastDesk(Desk);

impl Global for LastDesk {}

pub(super) fn last_desk(cx: &gpui_kit::App) -> Desk {
    cx.try_global::<LastDesk>()
        .map_or_default(|LastDesk(desk)| *desk)
}

impl Presentation {
    /// Takes a tool, or puts it away if it is in the hand already.
    pub(super) fn take(&mut self, tool: Tool, cx: &mut Context<Self>) {
        let tool = if self.hand.tool == tool {
            Tool::Pointer
        } else {
            tool
        };
        self.hold(tool, cx);
    }

    pub(super) fn hold(&mut self, tool: Tool, cx: &mut Context<Self>) {
        // What a guest draws would be seen by nobody else.
        let tool = if self.role.is_guest() {
            Tool::Pointer
        } else {
            tool
        };
        self.lift(cx);
        self.hand = Hand {
            tool,
            ..Hand::default()
        };
        cx.notify();
    }

    /// Takes the shapes, or the next one of them.
    pub(super) fn take_shape(&mut self, cx: &mut Context<Self>) {
        if self.hand.tool == Tool::Shape {
            self.arrange(|desk| desk.shape = desk.shape.next(), cx);
        } else {
            self.hold(Tool::Shape, cx);
        }
    }

    /// Changes the colour, the place of the toolbox and the like, also for the next talk.
    pub(super) fn arrange(&mut self, change: impl FnOnce(&mut Desk), cx: &mut Context<Self>) {
        let before = self.desk;
        change(&mut self.desk);
        if self.desk != before {
            let desk = self.desk;
            cx.update_default_global(|last: &mut LastDesk, _| last.0 = desk);
            cx.notify();
        }
    }

    /// Where one of the views has small pictures of all slides.
    pub(super) const fn strip(&self, part: Part) -> Strip {
        if !self.role.may_choose() {
            return Strip::Hidden;
        }
        match part {
            Part::Audience => self.desk.strip_for_all,
            Part::Speaker => self.desk.strip,
        }
    }

    pub(super) fn put_strip(&mut self, part: Part, strip: Strip, cx: &mut Context<Self>) {
        self.arrange(
            |desk| match part {
                Part::Audience => desk.strip_for_all = strip,
                Part::Speaker => desk.strip = strip,
            },
            cx,
        );
    }

    /// How far the eraser reaches on a slide, in points.
    pub(super) fn reach(&self, slide: usize) -> f32 {
        let page = self.deck.pages().get(slide);
        page.map_or(1.0, |page| page.width.min(page.height) * REACH)
    }

    /// The pointer is somewhere on the slide, or not on it any more.
    pub(super) fn point(&mut self, at: Option<Spot>, cx: &mut Context<Self>) {
        let is_drawn = matches!(self.hand.tool, Tool::Laser | Tool::Eraser);
        if !is_drawn || self.hand.at == at {
            return;
        }
        self.hand.at = at;
        match at.filter(|_| self.hand.tool == Tool::Laser) {
            Some(spot) => self.hand.trail.push(spot, cx.background_executor().now()),
            None => self.hand.trail = Trail::default(),
        }
        cx.notify();
    }

    /// The button goes down on a slide. Words are begun by the window that they are typed in.
    pub(super) fn press(&mut self, slide: usize, spot: Spot, cx: &mut Context<Self>) {
        let Some(&page) = self.deck.pages().get(slide) else {
            return;
        };
        let pen = Pen {
            hue: self.desk.hue,
            width: self.desk.width.line(page),
        };
        self.hand.pull = match self.hand.tool {
            Tool::Pen => {
                let points = vec![spot];
                Some(Pull::Draws(slide, Mark::Stroke { points, pen }))
            }
            Tool::Shape => {
                let shape = self.desk.shape;
                let (from, to) = (spot, spot);
                Some(Pull::Draws(
                    slide,
                    Mark::Shape {
                        shape,
                        from,
                        to,
                        pen,
                    },
                ))
            }
            Tool::Eraser => {
                let reach = self.reach(slide);
                self.ink.erase(slide, spot, reach);
                Some(Pull::Erases(spot))
            }
            Tool::Pointer | Tool::Laser | Tool::Text => None,
        };
        cx.notify();
    }

    /// The hand goes on with the button held down.
    pub(super) fn pull(&mut self, to: Spot, form: Form, cx: &mut Context<Self>) {
        let slide = self.slide();
        let reach = self.reach(slide);
        match &mut self.hand.pull {
            Some(Pull::Draws(_, mark)) => mark.go_on(to, form),
            Some(Pull::Erases(from)) => {
                for spot in between(*from, to, reach) {
                    self.ink.erase(slide, spot, reach);
                }
                *from = to;
            }
            None => return,
        }
        cx.notify();
    }

    /// The button is up. What was drawn stays.
    pub(super) fn lift(&mut self, cx: &mut Context<Self>) {
        if let Some(Pull::Draws(slide, mark)) = self.hand.pull.take() {
            self.ink.add(slide, mark);
        }
        cx.notify();
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        self.lift(cx);
        self.ink.undo(self.show.slide());
    }

    pub(super) fn redo(&mut self, cx: &mut Context<Self>) {
        self.lift(cx);
        self.ink.redo(self.show.slide());
    }

    pub(super) fn clear_slide(&mut self, cx: &mut Context<Self>) {
        self.lift(cx);
        self.ink.clear(self.show.slide());
    }

    pub(super) fn clear_all(&mut self, cx: &mut Context<Self>) {
        self.lift(cx);
        self.ink.clear_all();
    }
}

/// So many places on the way that nothing between them is missed by a quick hand.
fn between(from: Spot, to: Spot, step: f32) -> impl Iterator<Item = Spot> {
    let (x, y) = (to.x - from.x, to.y - from.y);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a slide is not longer than a few hundred steps"
    )]
    let steps = (x.hypot(y) / step.max(0.1)).ceil().clamp(1.0, 1000.0) as u16;
    (1..=steps).map(move |number| {
        let part = f32::from(number) / f32::from(steps);
        Spot {
            x: from.x + part * x,
            y: from.y + part * y,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_hand_leaves_no_gaps() {
        let (from, to) = (Spot { x: 0.0, y: 0.0 }, Spot { x: 95.0, y: 0.0 });
        let spots: Vec<_> = between(from, to, 10.0).collect();
        assert_eq!((spots.len(), spots[9]), (10, to));
        assert!(spots.windows(2).all(|it| it[1].x - it[0].x <= 10.0));
        assert_eq!(between(to, to, 10.0).count(), 1);
    }
}
