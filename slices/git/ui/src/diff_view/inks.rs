//! [`Inks`]: the colours of code on each background, worked out once for a palette.

use std::sync::Arc;

use gpui_kit::Hsla;
use onyx_git::{Side, Token};
use onyx_ui::ToHsla as _;
use onyx_ui::tokens::{Color, Edited, Palette, Vein};

const TOKENS: [Token; 7] = [
    Token::Comment,
    Token::Keyword,
    Token::Text,
    Token::Constant,
    Token::Function,
    Token::Type,
    Token::Sign,
];

/// The colours of code on each background.
#[derive(Clone, Debug)]
pub(super) struct Inks {
    pub(super) palette: Arc<Palette>,
    same: Inkwell,
    added: Inkwell,
    removed: Inkwell,
}

/// The colours on one background.
#[derive(Clone, Debug)]
pub(super) struct Inkwell {
    /// Behind the line. Nothing where it is the sheet.
    pub(super) line: Option<Hsla>,
    /// Behind the words that differ.
    pub(super) word: Hsla,
    pub(super) plain: Hsla,
    /// For numbers, and for remarks.
    pub(super) quiet: Hsla,
    /// For the sign that says what happened.
    pub(super) sign: Hsla,
    tokens: [Hsla; TOKENS.len()],
}

impl Inks {
    pub(super) fn new(palette: Arc<Palette>) -> Self {
        let edited = |edited| {
            let (line, word) = (palette.edited_line(edited), palette.edited_word(edited));
            // The stronger background decides, so that a word has one colour.
            Inkwell::new(&palette, Some(line), word, palette.edited(edited))
        };
        Self {
            same: Inkwell::new(&palette, None, palette.sheet, palette.muted),
            added: edited(Edited::Added),
            removed: edited(Edited::Removed),
            palette,
        }
    }

    pub(super) const fn on(&self, side: Side) -> &Inkwell {
        match side {
            Side::Old(_) => &self.removed,
            Side::New(_) => &self.added,
            Side::Both { .. } => &self.same,
        }
    }
}

impl Inkwell {
    fn new(palette: &Palette, line: Option<Color>, word: Color, sign: Color) -> Self {
        let ink = |color| palette.readable_on(color, word).hsla();
        Self {
            line: line.map(Color::hsla),
            word: word.hsla(),
            plain: ink(palette.text),
            quiet: ink(palette.muted),
            sign: ink(sign),
            // As in the editor.
            tokens: TOKENS.map(|token| {
                ink(match token {
                    Token::Comment | Token::Sign => palette.muted,
                    Token::Keyword => palette.vein(Vein::Orchid),
                    Token::Text => palette.vein(Vein::Jade),
                    Token::Constant => palette.vein(Vein::Amber),
                    Token::Function => palette.vein(Vein::Azure),
                    Token::Type => palette.vein(Vein::Coral),
                })
            }),
        }
    }

    pub(super) const fn token(&self, token: Token) -> Hsla {
        // The tokens stand in the order of their type.
        self.tokens[token as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_stand_in_the_order_of_their_type() {
        for (place, token) in TOKENS.into_iter().enumerate() {
            assert_eq!(token as usize, place);
        }
    }
}
