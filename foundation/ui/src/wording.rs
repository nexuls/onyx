//! Turns what an error says into a line of its own.

use gpui_kit::SharedString;

/// Errors begin in lower case and have no full stop, to be part of a longer sentence. Here
/// they stand alone.
#[must_use]
pub fn sentence(words: &str) -> SharedString {
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    let whole: String = first.chain(letters).chain(['.']).collect();
    whole.into()
}

#[cfg(test)]
mod tests {
    use super::sentence;

    #[test]
    fn a_line_begins_large_and_ends() {
        assert_eq!(sentence("über all"), "Über all.");
    }
}
