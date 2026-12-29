//! [`Mark`]: one thing that was drawn: a line by hand, a shape, or words.

use crate::Hue;

/// A place on a page, in points from its upper left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    /// To the right.
    pub x: f32,
    /// Down.
    pub y: f32,
}

impl Spot {
    fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

/// What a line looks like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pen {
    /// Its colour.
    pub hue: Hue,
    /// In points.
    pub width: f32,
}

/// What can be drawn with one pull.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// A straight line.
    Line,
    /// One that points where the hand has ended.
    #[default]
    Arrow,
    /// From one corner to the other. It is not filled.
    Rectangle,
    /// The largest one in such a rectangle.
    Ellipse,
}

impl Shape {
    /// In the order in which they are offered.
    pub const ALL: [Self; 4] = [Self::Line, Self::Arrow, Self::Rectangle, Self::Ellipse];

    /// The one that a key chooses after this one.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Line => Self::Arrow,
            Self::Arrow => Self::Rectangle,
            Self::Rectangle => Self::Ellipse,
            Self::Ellipse => Self::Line,
        }
    }

    /// Where it has to end to be even: a square, a circle, or a line that is level, upright
    /// or halfway between.
    #[expect(
        clippy::many_single_char_names,
        reason = "they are what they are called in any book"
    )]
    fn even(self, from: Spot, to: Spot) -> Spot {
        let (x, y) = (to.x - from.x, to.y - from.y);
        match self {
            Self::Line | Self::Arrow => {
                let step = std::f32::consts::FRAC_PI_4;
                let (s, c) = ((y.atan2(x) / step).round() * step).sin_cos();
                let r = x.hypot(y);
                Spot {
                    x: from.x + r * c,
                    y: from.y + r * s,
                }
            }
            Self::Rectangle | Self::Ellipse => {
                let side = x.abs().max(y.abs());
                Spot {
                    x: from.x + side.copysign(x),
                    y: from.y + side.copysign(y),
                }
            }
        }
    }
}

/// Whether a shape follows the hand, or is as even as can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// It ends where the hand is.
    Free,
    /// A square, a circle, or a line that is level, upright or halfway between.
    Even,
}

/// Something on a page.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// A line by hand. It has at least one point.
    Stroke {
        /// Where the hand was.
        points: Vec<Spot>,
        /// What it held.
        pen: Pen,
    },
    /// Drawn with one pull.
    Shape {
        /// Which one.
        shape: Shape,
        /// Where the pull began.
        from: Spot,
        /// Where it has ended.
        to: Spot,
        /// What its line looks like.
        pen: Pen,
    },
    /// One line of words.
    Text {
        /// The upper left corner.
        at: Spot,
        /// What it says.
        words: String,
        /// Its colour.
        hue: Hue,
        /// How high a letter is.
        height: f32,
        /// How long the words are.
        length: f32,
    },
}

/// Lines are this much higher than their letters.
pub const LINE: f32 = 1.25;
/// Points of a line by hand, after which it goes on as another one. It takes half a minute to
/// draw that many, and the whole line is sent to guests at once.
const MOST_POINTS: usize = 2500;
/// Corners of an ellipse. So many that none is seen on a large screen.
const CORNERS: u8 = 96;

impl Mark {
    /// The hand goes on to another place while it draws.
    pub fn go_on(&mut self, spot: Spot, form: Form) {
        match self {
            Self::Stroke { points, pen } => {
                // The hand trembles, and thousands of points help nobody.
                let last = points.last().copied();
                if last.is_none_or(|last| last.distance(spot) > pen.width / 4.0) {
                    points.push(spot);
                }
            }
            Self::Shape {
                shape, from, to, ..
            } => {
                *to = match form {
                    Form::Free => spot,
                    Form::Even => shape.even(*from, spot),
                };
            }
            Self::Text { .. } => {}
        }
    }

    /// The line that goes on from here, if this one is as long as one can be.
    #[must_use]
    pub fn next_part(&self) -> Option<Self> {
        match self {
            Self::Stroke { points, pen } if points.len() >= MOST_POINTS => Some(Self::Stroke {
                points: vec![*points.last()?],
                pen: *pen,
            }),
            Self::Stroke { .. } | Self::Shape { .. } | Self::Text { .. } => None,
        }
    }

    /// Whether there is something to see. A click with a shape draws none.
    #[must_use]
    pub fn is_seen(&self) -> bool {
        match self {
            Self::Stroke { points, .. } => !points.is_empty(),
            Self::Shape { from, to, pen, .. } => from.distance(*to) > pen.width,
            Self::Text { words, .. } => !words.trim().is_empty(),
        }
    }

    /// The lines that it is made of, each as the corners on its way. Words have none.
    #[must_use]
    pub fn lines(&self) -> Vec<Vec<Spot>> {
        match self {
            Self::Stroke { points, .. } => vec![points.clone()],
            Self::Text { .. } => Vec::new(),
            Self::Shape {
                shape,
                from: a,
                to: b,
                pen,
            } => match shape {
                Shape::Line => vec![vec![*a, *b]],
                Shape::Arrow => vec![vec![*a, *b], head(*a, *b, pen.width)],
                Shape::Rectangle => {
                    let (c, d) = (Spot { x: b.x, y: a.y }, Spot { x: a.x, y: b.y });
                    vec![vec![*a, c, *b, d, *a]]
                }
                Shape::Ellipse => vec![ellipse(*a, *b)],
            },
        }
    }

    /// Whether something round touches it.
    pub(super) fn is_touched(&self, spot: Spot, reach: f32) -> bool {
        match self {
            Self::Text {
                at, height, length, ..
            } => {
                let (right, bottom) = (at.x + length, at.y + height * LINE);
                let nearest = Spot {
                    x: spot.x.clamp(at.x, right.max(at.x)),
                    y: spot.y.clamp(at.y, bottom.max(at.y)),
                };
                spot.distance(nearest) <= reach
            }
            Self::Stroke { pen, .. } | Self::Shape { pen, .. } => {
                let reach = reach + pen.width / 2.0;
                let touches = |line: &Vec<Spot>| match line.as_slice() {
                    [only] => only.distance(spot) <= reach,
                    line => line
                        .windows(2)
                        .any(|ends| from_line(spot, ends[0], ends[1]) <= reach),
                };
                self.lines().iter().any(touches)
            }
        }
    }
}

/// The two short lines at the end of an arrow.
fn head(from: Spot, to: Spot, width: f32) -> Vec<Spot> {
    let length = (width * 5.0).min(from.distance(to) * 0.6);
    let back = (from.y - to.y).atan2(from.x - to.x);
    let end = |turn: f32| {
        let (sin, cos) = (back + turn).sin_cos();
        Spot {
            x: to.x + length * cos,
            y: to.y + length * sin,
        }
    };
    vec![end(0.5), to, end(-0.5)]
}

fn ellipse(a: Spot, b: Spot) -> Vec<Spot> {
    let (x, y) = (f32::midpoint(a.x, b.x), f32::midpoint(a.y, b.y));
    let (wide, high) = ((b.x - a.x).abs() / 2.0, (b.y - a.y).abs() / 2.0);
    (0..=CORNERS)
        .map(|corner| {
            let (sin, cos) =
                (f32::from(corner) / f32::from(CORNERS) * std::f32::consts::TAU).sin_cos();
            Spot {
                x: x + wide * cos,
                y: y + high * sin,
            }
        })
        .collect()
}

/// How far a spot is from a line between two others.
fn from_line(spot: Spot, a: Spot, b: Spot) -> f32 {
    let (x, y) = (b.x - a.x, b.y - a.y);
    let square = x * x + y * y;
    let along = if square > 0.0 {
        (((spot.x - a.x) * x + (spot.y - a.y) * y) / square).clamp(0.0, 1.0)
    } else {
        0.0
    };
    spot.distance(Spot {
        x: a.x + along * x,
        y: a.y + along * y,
    })
}
