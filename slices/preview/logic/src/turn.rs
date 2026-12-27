//! [`Turn`]: how far the user has turned a picture. Only the view, never the file.

use crate::{Decoded, Picture, Size};

/// Quarters of a full turn, with the clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    /// As it is in the file.
    #[default]
    None,
    /// What was on top is at the right.
    Right,
    /// Upside down.
    Around,
    /// What was on top is at the left.
    Left,
}

impl Turn {
    /// A quarter further with the clock.
    #[must_use]
    pub const fn to_the_right(self) -> Self {
        Self::from_quarters(self.quarters() + 1)
    }

    /// A quarter further against the clock.
    #[must_use]
    pub const fn to_the_left(self) -> Self {
        Self::from_quarters(self.quarters() + 3)
    }

    /// What is missing for something that is turned like `before`.
    #[must_use]
    pub const fn since(self, before: Self) -> Self {
        Self::from_quarters(self.quarters() + 4 - before.quarters())
    }

    const fn quarters(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Right => 1,
            Self::Around => 2,
            Self::Left => 3,
        }
    }

    const fn from_quarters(quarters: u8) -> Self {
        match quarters % 4 {
            1 => Self::Right,
            2 => Self::Around,
            3 => Self::Left,
            _ => Self::None,
        }
    }

    const fn size(self, size: Size) -> Size {
        match self {
            Self::None | Self::Around => size,
            Self::Right | Self::Left => Size {
                width: size.height,
                height: size.width,
            },
        }
    }
}

impl Decoded {
    /// The same picture, turned. Takes a moment for a large one.
    #[must_use]
    pub fn turned(self, turn: Turn) -> Self {
        Self {
            original: turn.size(self.original),
            picture: self.picture.turned(turn),
        }
    }
}

impl Picture {
    fn turned(self, turn: Turn) -> Self {
        if turn == Turn::None {
            return self;
        }
        let (from, to) = (self.size(), turn.size(self.size()));
        let (across, down) = (from.width as usize, from.height as usize);
        let (pixels, _) = self.pixels().as_chunks::<4>();
        let mut turned = Vec::with_capacity(self.pixels().len());
        let mut take = |pixel: Option<&[u8; 4]>| {
            turned.extend_from_slice(pixel.unwrap_or(&[0; 4]));
        };
        match turn {
            Turn::None => {}
            Turn::Around => pixels.iter().rev().for_each(|pixel| take(Some(pixel))),
            // Each new row is a column of before, read upwards or downwards.
            Turn::Right => {
                for column in 0..across {
                    for row in (0..down).rev() {
                        take(pixels.get(row * across + column));
                    }
                }
            }
            Turn::Left => {
                for column in (0..across).rev() {
                    for row in 0..down {
                        take(pixels.get(row * across + column));
                    }
                }
            }
        }
        // There are as many pixels as before, so it always is one.
        Self::new(to, turned).unwrap_or(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three pixels in a row, numbered.
    fn row() -> Decoded {
        let size = Size {
            width: 3,
            height: 1,
        };
        let pixels = [1, 2, 3].iter().flat_map(|&number| [number; 4]).collect();
        Decoded {
            picture: Picture::new(size, pixels).unwrap(),
            original: Size {
                width: 30,
                height: 10,
            },
        }
    }

    fn numbers(decoded: &Decoded) -> (u32, Vec<u8>) {
        let pixels = decoded.picture.pixels().iter().step_by(4).copied();
        (decoded.picture.size().width, pixels.collect())
    }

    #[test]
    fn the_pixels_go_along() {
        let turned = |turn| row().turned(turn);
        assert_eq!(numbers(&turned(Turn::Right)), (1, vec![1, 2, 3]));
        assert_eq!(numbers(&turned(Turn::Around)), (3, vec![3, 2, 1]));
        assert_eq!(numbers(&turned(Turn::Left)), (1, vec![3, 2, 1]));
        assert_eq!(turned(Turn::Left).original.height, 30);
        // Twice to the right is around, whatever the shape.
        let twice = turned(Turn::Right).turned(Turn::Right);
        assert_eq!(twice, turned(Turn::Around));
    }

    #[test]
    fn four_quarters_are_nothing() {
        let mut turn = Turn::None;
        for _ in 0..4 {
            assert_eq!(turn.to_the_right().to_the_left(), turn);
            assert_eq!(turn.to_the_left().since(turn), Turn::Left);
            turn = turn.to_the_right();
        }
        assert_eq!(turn, Turn::None);
    }
}
