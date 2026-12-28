//! [`Desk`]: what the speaker has in the hand during a talk, and how it is laid out.

use crate::{PageSize, Shape};

/// What the pointer does on a slide.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Goes on with a click, and opens links.
    #[default]
    Pointer,
    /// Shows a red dot. A click goes on as well.
    Laser,
    /// Draws by hand.
    Pen,
    /// Takes away the marks that it touches.
    Eraser,
    /// Writes where it is clicked.
    Text,
    /// Draws the shape that was chosen last.
    Shape,
}

impl Tool {
    /// Whether it changes what is drawn. A click then does not show the next slide.
    #[must_use]
    pub const fn draws(self) -> bool {
        match self {
            Self::Pen | Self::Eraser | Self::Text | Self::Shape => true,
            Self::Pointer | Self::Laser => false,
        }
    }
}

/// The colours to draw with. A few that can be told apart from the last row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hue {
    /// For what matters.
    #[default]
    Red,
    /// Seen on dark slides.
    Yellow,
    /// For what is right.
    Green,
    /// Quieter than red.
    Blue,
    /// For light slides.
    Black,
    /// For dark slides, or to cover something.
    White,
}

impl Hue {
    /// In the order in which they are offered.
    pub const ALL: [Self; 6] = [
        Self::Red,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Black,
        Self::White,
    ];
}

/// How thick lines are, and how large words are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Width {
    /// For notes between lines.
    Thin,
    /// Seen from the last row.
    #[default]
    Medium,
    /// To mark a large part.
    Thick,
}

impl Width {
    /// In the order in which they are offered.
    pub const ALL: [Self; 3] = [Self::Thin, Self::Medium, Self::Thick];

    /// The width of a line in points. It looks the same on slides of any size.
    #[must_use]
    pub fn line(self, page: PageSize) -> f32 {
        let part = match self {
            Self::Thin => 0.003,
            Self::Medium => 0.006,
            Self::Thick => 0.012,
        };
        part * page.width.min(page.height)
    }

    /// The height of letters in points.
    #[must_use]
    pub fn letters(self, page: PageSize) -> f32 {
        let part = match self {
            Self::Thin => 0.04,
            Self::Medium => 0.06,
            Self::Thick => 0.09,
        };
        part * page.width.min(page.height)
    }
}

/// Where small pictures of all slides are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Strip {
    /// Nowhere. The slide has all the room.
    #[default]
    Hidden,
    /// Below each other, left of the slide.
    Left,
    /// Beside each other, below the slide.
    Bottom,
}

impl Strip {
    /// The one that a key shows after this one.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Hidden => Self::Left,
            Self::Left => Self::Bottom,
            Self::Bottom => Self::Hidden,
        }
    }
}

/// Where the toolbox is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dock {
    /// Where the hand rarely has to go.
    #[default]
    BottomLeft,
    /// In the middle of the lower edge.
    Bottom,
    /// In the lower right corner.
    BottomRight,
    /// In the upper right corner.
    TopRight,
    /// In the middle of the upper edge.
    Top,
    /// In the upper left corner.
    TopLeft,
}

impl Dock {
    /// The one that is nearest to a place, given as parts of the way from the first corner to
    /// the last.
    #[must_use]
    pub fn nearest(across: f32, down: f32) -> Self {
        let is_above = down < 0.5;
        if across < 0.25 {
            if is_above {
                Self::TopLeft
            } else {
                Self::BottomLeft
            }
        } else if across > 0.75 {
            if is_above {
                Self::TopRight
            } else {
                Self::BottomRight
            }
        } else if is_above {
            Self::Top
        } else {
            Self::Bottom
        }
    }

    /// The next one around the slide.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::BottomLeft => Self::Bottom,
            Self::Bottom => Self::BottomRight,
            Self::BottomRight => Self::TopRight,
            Self::TopRight => Self::Top,
            Self::Top => Self::TopLeft,
            Self::TopLeft => Self::BottomLeft,
        }
    }

    /// Whether it is above the middle.
    #[must_use]
    pub const fn is_above(self) -> bool {
        match self {
            Self::TopLeft | Self::Top | Self::TopRight => true,
            Self::BottomLeft | Self::Bottom | Self::BottomRight => false,
        }
    }
}

/// The choices that stay from one talk to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Desk {
    /// The colour of the next mark.
    pub hue: Hue,
    /// How thick it gets.
    pub width: Width,
    /// Which shape [`Tool::Shape`] draws.
    pub shape: Shape,
    /// Where the speaker has small pictures of all slides.
    pub strip: Strip,
    /// Where they are in the window that everybody sees.
    pub strip_for_all: Strip,
    /// Where the toolbox is.
    pub dock: Dock,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toolbox_goes_to_the_nearest_place() {
        for (at, dock) in [
            ((0.1, 0.9), Dock::BottomLeft),
            ((0.5, 0.9), Dock::Bottom),
            ((0.9, 0.6), Dock::BottomRight),
            ((0.0, 0.0), Dock::TopLeft),
            ((0.5, 0.2), Dock::Top),
            // It was dragged out of the window.
            ((1.4, -0.3), Dock::TopRight),
        ] {
            assert_eq!(Dock::nearest(at.0, at.1), dock, "{at:?}");
        }
    }

    #[test]
    fn going_on_comes_to_every_place_once() {
        let mut dock = Dock::default();
        let mut seen = vec![dock];
        for _ in 0..5 {
            dock = dock.next();
            assert!(!seen.contains(&dock));
            seen.push(dock);
        }
        assert_eq!(dock.next(), Dock::default());
    }
}
