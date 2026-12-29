//! [`Hand`]: what a hand does on a slide: point, draw and erase.
//!
//! It is a part of the talk and not of a window, since both views show it.

use std::time::Instant;

use onyx_preview::{Form, Ink, Mark, PageSize, Pen, Spot, Tool, Width};

use super::laser::Trail;
use super::touch::{Brush, Touch};

/// What a hand holds and does.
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
    /// Something that is drawn on another computer.
    Elsewhere,
}

impl Hand {
    /// One that has just taken a tool.
    pub(super) fn with(tool: Tool) -> Self {
        Self {
            tool,
            ..Self::default()
        }
    }

    /// What is being drawn on a slide.
    pub(super) fn draft(&self, slide: usize) -> Option<&Mark> {
        match &self.pull {
            Some(Pull::Draws(on, mark)) if *on == slide => Some(mark),
            Some(Pull::Draws(..) | Pull::Erases(_) | Pull::Elsewhere) | None => None,
        }
    }

    pub(super) const fn is_busy(&self) -> bool {
        self.pull.is_some()
    }

    /// Remembers what it does, which happens on another computer.
    pub(super) fn reach_out(&mut self, touch: &Touch) {
        match touch {
            Touch::Point(at) => self.at = *at,
            Touch::Press(..) => self.pull = Some(Pull::Elsewhere),
            Touch::Lift => self.pull = None,
            Touch::Pull(..)
            | Touch::Write { .. }
            | Touch::Undo
            | Touch::Redo
            | Touch::Clear
            | Touch::ClearAll => {}
        }
    }

    pub(super) fn point(&mut self, at: Option<Spot>, now: Instant) {
        self.at = at;
        match at {
            Some(spot) => self.trail.push(spot, now),
            None => self.trail = Trail::default(),
        }
    }

    pub(super) fn press(
        &mut self,
        (slide, page): (usize, PageSize),
        brush: Brush,
        at: Spot,
        reach: f32,
        ink: &mut Ink,
    ) {
        self.lift(ink);
        let pen = |hue, width: Width| Pen {
            hue,
            width: width.line(page),
        };
        self.pull = Some(match brush {
            Brush::Pen(hue, width) => {
                let (points, pen) = (vec![at], pen(hue, width));
                Pull::Draws(slide, Mark::Stroke { points, pen })
            }
            Brush::Shape(shape, hue, width) => {
                let (from, to, pen) = (at, at, pen(hue, width));
                let mark = Mark::Shape {
                    shape,
                    from,
                    to,
                    pen,
                };
                Pull::Draws(slide, mark)
            }
            Brush::Eraser => {
                ink.erase(slide, at, reach);
                Pull::Erases(at)
            }
        });
    }

    pub(super) fn pull(&mut self, slide: usize, to: Spot, form: Form, reach: f32, ink: &mut Ink) {
        match &mut self.pull {
            Some(Pull::Draws(on, mark)) => {
                mark.go_on(to, form);
                if let Some(next) = mark.next_part() {
                    ink.add(*on, std::mem::replace(mark, next));
                }
            }
            Some(Pull::Erases(from)) => {
                for spot in between(*from, to, reach) {
                    ink.erase(slide, spot, reach);
                }
                *from = to;
            }
            Some(Pull::Elsewhere) | None => {}
        }
    }

    /// What was drawn stays.
    pub(super) fn lift(&mut self, ink: &mut Ink) {
        if let Some(Pull::Draws(slide, mark)) = self.pull.take() {
            ink.add(slide, mark);
        }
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
