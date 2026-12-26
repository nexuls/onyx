//! Makes the message of a commit fit into a narrow card. Its lines were wrapped by hand
//! for a terminal, and what stands in backticks is code.

use std::ops::Range;

/// A line that the next word would have made longer than this was wrapped, and the next one
/// goes on with the same sentence.
const WRAPPED: usize = 60;

/// Text for people, and where in it code is, in bytes.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Message {
    pub(super) text: String,
    pub(super) code: Vec<Range<usize>>,
}

impl Message {
    pub(super) fn new(body: &str) -> Self {
        let mut message = Self::default();
        for (place, paragraph) in unwrap(body).iter().enumerate() {
            if place > 0 {
                message.text.push('\n');
            }
            message.add(paragraph);
        }
        message
    }

    /// Takes a line, without the backticks around code.
    fn add(&mut self, line: &str) {
        let mut rest = line;
        while let Some((before, after)) = rest.split_once('`') {
            let Some((code, after)) = after.split_once('`').filter(|(code, _)| !code.is_empty())
            else {
                break;
            };
            self.text.push_str(before);
            let start = self.text.len();
            self.text.push_str(code);
            self.code.push(start..self.text.len());
            rest = after;
        }
        self.text.push_str(rest);
    }
}

/// Joins lines that belong together. Lists, code and lines that end early stay as they are.
fn unwrap(body: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    // How long the line above was, as it was written.
    let mut above = 0;
    for line in body.lines() {
        let word = line.split(' ').next().unwrap_or_default();
        let length = line.chars().count();
        let goes_on = above > 0
            && !begins_something(line, word)
            && above + 1 + word.chars().count() > WRAPPED;
        match lines.last_mut() {
            Some(last) if goes_on => {
                last.push(' ');
                last.push_str(line);
            }
            _ => lines.push(line.to_owned()),
        }
        above = length;
    }
    lines
}

fn begins_something(line: &str, word: &str) -> bool {
    let number = word.strip_suffix(['.', ')']);
    let is_number = |digits: &str| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    line.trim().is_empty()
        || line.starts_with([' ', '\t', '#', '>', '|'])
        || matches!(word, "-" | "*" | "+" | "•")
        || word.starts_with("```")
        || number.is_some_and(is_number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_are_joined_and_lists_are_not() {
        let body = "The interface font has no weight that makes a name stand out. The\n\
             wordmarks are paths.\n\n\
             - One point that is so long that it nearly fills all of a line here\n\
             - Another\n\
             Short.\n\
             Reviewed-by: Ada";
        let message = Message::new(body);
        let wanted = "The interface font has no weight that makes a name stand out. The \
             wordmarks are paths.\n\n\
             - One point that is so long that it nearly fills all of a line here\n\
             - Another\n\
             Short.\n\
             Reviewed-by: Ada";
        assert_eq!(message.text, wanted);
        assert_eq!(message.code, Vec::<Range<usize>>::new());
    }

    #[test]
    fn code_is_found_in_backticks() {
        let message = Message::new("Use `ä b` and `c`, not ` alone");
        assert_eq!(message.text, "Use ä b and c, not ` alone");
        let code: Vec<_> = message
            .code
            .iter()
            .map(|r| &message.text[r.clone()])
            .collect();
        assert_eq!(code, ["ä b", "c"]);
    }
}
