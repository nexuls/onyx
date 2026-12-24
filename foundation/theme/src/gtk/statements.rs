//! Splits a style sheet into statements.
//!
//! Comments are dropped, and so is everything inside `@media`. Those blocks
//! redefine colours for other situations, such as the opposite light or dark
//! variant, and would replace the ones we want.

/// The statements of a style sheet: text that ends with `;` or `}`.
pub(super) fn statements(css: &str) -> impl Iterator<Item = &str> {
    Statements {
        rest: css,
        media: Vec::new(),
    }
}

struct Statements<'a> {
    rest: &'a str,
    /// For each open block, whether it is, or is inside, an `@media` block.
    media: Vec<bool>,
}

impl<'a> Iterator for Statements<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        loop {
            self.skip_space_and_comments();
            let end = self.rest.find([';', '{', '}'])?;
            let (text, after) = self.rest.split_at(end);
            // All three are ASCII, so one byte is one character.
            self.rest = &after[1..];
            let text = text.trim();
            let inside = self.media.last().copied().unwrap_or(false);
            if after.starts_with('{') {
                self.media.push(inside || text.starts_with("@media"));
                continue;
            }
            if after.starts_with('}') {
                self.media.pop();
            }
            if !inside && !text.is_empty() {
                return Some(text);
            }
        }
    }
}

impl Statements<'_> {
    /// Comments between statements are skipped. One inside a statement stays,
    /// which spoils only that statement.
    fn skip_space_and_comments(&mut self) {
        loop {
            self.rest = self.rest.trim_start();
            let Some(comment) = self.rest.strip_prefix("/*") else {
                return;
            };
            self.rest = comment.split_once("*/").map_or("", |(_, rest)| rest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::statements;

    fn list(css: &str) -> Vec<&str> {
        statements(css).collect()
    }

    #[test]
    fn comments_and_blocks_are_split() {
        let css = "/* a; b */ @define-color x red; :root { --y: 1; --z: 2 } p{}";
        assert_eq!(list(css), ["@define-color x red", "--y: 1", "--z: 2"]);
    }

    #[test]
    fn media_blocks_are_left_out() {
        let css = "a: 1; @media (x) { :root { b: 2; } c: 3; } d: 4;";
        assert_eq!(list(css), ["a: 1", "d: 4"]);
    }

    #[test]
    fn broken_input_ends_quietly() {
        for css in ["", "}", "}}}", "/* open", "a {", "a: 1"] {
            assert_eq!(list(css), Vec::<&str>::new(), "{css:?}");
        }
    }
}
