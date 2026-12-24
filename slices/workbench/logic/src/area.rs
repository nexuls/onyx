//! [`Area`]: a rectangle, and the sides and directions it can be cut along.
//!
//! The same type serves two units: fractions of the workspace, in which a layout
//! is kept so that it survives any window size, and pixels on screen.

/// Which way two areas lie next to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Left and right.
    Horizontal,
    /// Above and below.
    Vertical,
}

/// An edge of an area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    /// The direction in which this side and its opposite lie.
    #[must_use]
    pub const fn axis(self) -> Axis {
        match self {
            Self::Left | Self::Right => Axis::Horizontal,
            Self::Top | Self::Bottom => Axis::Vertical,
        }
    }

    /// Whether this side comes first when reading.
    #[must_use]
    pub const fn is_first(self) -> bool {
        matches!(self, Self::Left | Self::Top)
    }
}

/// How much the first of two neighbours takes. Never so much or so little that
/// one of them disappears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share(f32);

impl Share {
    /// Both get the same.
    pub const HALF: Self = Self(0.5);
    const LEAST: f32 = 0.1;

    /// The nearest allowed share. Anything that is not a number is a half.
    #[must_use]
    pub const fn new(share: f32) -> Self {
        if share.is_nan() {
            return Self::HALF;
        }
        Self(share.clamp(Self::LEAST, 1.0 - Self::LEAST))
    }

    /// The part of the first neighbour, between 0 and 1.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

/// A rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(missing_docs, reason = "the names are the documentation")]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    /// All of a workspace, in fractions.
    pub const WHOLE: Self = Self {
        left: 0.0,
        top: 0.0,
        width: 1.0,
        height: 1.0,
    };

    /// Whether a point lies inside. The far edges belong to the neighbours.
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let (x, y) = (x - self.left, y - self.top);
        (0.0..self.width).contains(&x) && (0.0..self.height).contains(&y)
    }

    /// Both parts of a cut, the left or upper one first.
    #[must_use]
    pub fn cut(self, axis: Axis, share: Share) -> (Self, Self) {
        let (mut first, mut second) = (self, self);
        match axis {
            Axis::Horizontal => {
                first.width = self.width * share.get();
                second.left += first.width;
                second.width -= first.width;
            }
            Axis::Vertical => {
                first.height = self.height * share.get();
                second.top += first.height;
                second.height -= first.height;
            }
        }
        (first, second)
    }

    /// The half next to a side.
    #[must_use]
    pub fn half(self, side: Side) -> Self {
        let (first, second) = self.cut(side.axis(), Share::HALF);
        if side.is_first() { first } else { second }
    }

    /// Pressed flat against a side. New panes grow from here.
    #[must_use]
    pub fn flat(self, side: Side) -> Self {
        match side {
            Side::Left => Self { width: 0.0, ..self },
            Side::Right => Self {
                left: self.left + self.width,
                width: 0.0,
                ..self
            },
            Side::Top => Self {
                height: 0.0,
                ..self
            },
            Side::Bottom => Self {
                top: self.top + self.height,
                height: 0.0,
                ..self
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_never_hides_a_neighbour() {
        assert_eq!(Share::new(-3.0), Share::new(0.1));
        assert_eq!(Share::new(7.0), Share::new(0.9));
        assert_eq!(Share::new(f32::NAN), Share::HALF);
    }

    #[test]
    fn a_new_pane_grows_from_its_own_edge() {
        let right = Area::WHOLE.half(Side::Right);
        assert_eq!((right.left, right.width), (0.5, 0.5));
        let flat = right.flat(Side::Right);
        assert_eq!((flat.left, flat.width, flat.height), (1.0, 0.0, 1.0));
    }
}
