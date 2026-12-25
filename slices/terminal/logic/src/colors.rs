//! [`Colors`]: what the numbers mean that programs use for colours.

use alacritty_terminal::term::color::Colors as Changed;
use alacritty_terminal::vte::ansi::{Color as Asked, NamedColor, Rgb};
use onyx_theme::Color;

/// The colours that a theme chooses. All others follow from these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    /// Black, red, green, yellow, blue, magenta, cyan and white, and then the
    /// bright ones.
    pub ansi: [Color; 16],
    /// Text that asks for nothing else.
    pub text: Color,
    /// Behind it.
    pub ground: Color,
    /// The cursor.
    pub cursor: Color,
}

impl Colors {
    /// What a program gets that asks for a colour. `changed` holds those that a
    /// program has set itself.
    pub(crate) fn resolve(&self, asked: Asked, changed: &Changed) -> Color {
        let index = match asked {
            Asked::Spec(color) => return from_rgb(color),
            Asked::Indexed(index) => usize::from(index),
            Asked::Named(name) => name as usize,
        };
        changed[index].map_or_else(|| self.of_index(index), from_rgb)
    }

    /// The colour with a number, as in the table of `alacritty_terminal`.
    pub(crate) fn of_index(&self, index: usize) -> Color {
        const DIM: usize = NamedColor::DimBlack as usize;
        const DIM_END: usize = NamedColor::DimWhite as usize;
        const GROUND: usize = NamedColor::Background as usize;
        const CURSOR: usize = NamedColor::Cursor as usize;
        const DIM_TEXT: usize = NamedColor::DimForeground as usize;
        match index {
            0..16 => self.ansi[index],
            16..=255 => fixed(index),
            GROUND => self.ground,
            CURSOR => self.cursor,
            DIM..=DIM_END => self.dim(self.ansi[index - DIM]),
            DIM_TEXT => self.dim(self.text),
            // The usual text, and the bright one, which is the same here.
            _ => self.text,
        }
    }

    /// A colour a third of the way to the ground.
    pub(crate) fn dim(&self, color: Color) -> Color {
        color.mix(self.ground, 1.0 / 3.0)
    }
}

/// The colours from 16 on are the same everywhere: a cube, and a row of grays.
fn fixed(index: usize) -> Color {
    let level = |step: usize| if step == 0 { 0 } else { 55 + 40 * step };
    let byte = |level: usize| u8::try_from(level).unwrap_or(u8::MAX);
    if index < 232 {
        let index = index - 16;
        let [red, green, blue] = [index / 36, index / 6 % 6, index % 6].map(level);
        Color::rgb(byte(red), byte(green), byte(blue))
    } else {
        let gray = byte(8 + 10 * (index - 232));
        Color::rgb(gray, gray, gray)
    }
}

pub(crate) fn to_rgb(color: Color) -> Rgb {
    let [_, r, g, b] = color.to_hex().to_be_bytes();
    Rgb { r, g, b }
}

const fn from_rgb(color: Rgb) -> Color {
    Color::rgb(color.r, color.g, color.b)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Every colour is another one.
    pub(crate) fn colors() -> Colors {
        let mut number = 0;
        Colors {
            ansi: [(); 16].map(|()| {
                number += 1;
                Color::rgb(number, 0, 0)
            }),
            text: Color::rgb(240, 240, 240),
            ground: Color::rgb(30, 30, 30),
            cursor: Color::rgb(0, 200, 0),
        }
    }

    #[test]
    fn numbers_mean_what_they_mean_in_other_terminals() {
        let colors = colors();
        let mut changed = Changed::default();
        let named = |name| colors.resolve(Asked::Named(name), &Changed::default());
        assert_eq!(named(NamedColor::Red), Color::rgb(2, 0, 0));
        assert_eq!(named(NamedColor::Foreground), colors.text);
        assert_eq!(named(NamedColor::BrightForeground), colors.text);
        assert_eq!(named(NamedColor::Background), colors.ground);
        assert_eq!(named(NamedColor::DimForeground), Color::rgb(170, 170, 170));
        for (index, wanted) in [
            (16, (0, 0, 0)),
            (21, (0, 0, 255)),
            (208, (255, 135, 0)),
            (231, (255, 255, 255)),
            (232, (8, 8, 8)),
            (255, (238, 238, 238)),
        ] {
            let color = colors.resolve(Asked::Indexed(index), &changed);
            assert_eq!(color, Color::rgb(wanted.0, wanted.1, wanted.2), "{index}");
        }
        changed[1] = Some(Rgb { r: 9, g: 9, b: 9 });
        let color = colors.resolve(Asked::Indexed(1), &changed);
        assert_eq!(color, Color::rgb(9, 9, 9));
    }
}
