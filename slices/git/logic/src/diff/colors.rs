//! The colours of code: which part of a line is a word of the language, a text, or a
//! comment.
//!
//! The editor has colours of its own, but the Kit keeps them to itself. Both use the
//! same descriptions of languages, and so agree mostly. A diff shows only pieces of
//! a file, so whatever began above a hunk, such as a long comment, is not known here.

use std::ops::{ControlFlow, Range};

use syntect::parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet};

use super::{Sheet, Side};
use crate::RepoPath;

mod language;
mod token;

pub use token::Token;

/// The coloured parts of a line, from left to right.
pub type Colors = Vec<(Range<usize>, Token)>;

/// Such lines were made by programs, and looking through them takes very long.
const LONGEST: usize = 1_000;

impl Sheet {
    /// Finds the colours of the lines, from top to bottom, and hands them over one line
    /// at a time. Ends early when `take` wants no more. Nothing comes if the language is
    /// not known.
    ///
    /// Reads some ten thousand lines in a second, so a large file has colours at its
    /// top long before its end is reached.
    pub fn colors(&self, path: &RepoPath, mut take: impl FnMut(Colors) -> ControlFlow<()>) {
        let languages = language::all();
        let first = self.lines.first().map_or("", |line| &*line.text);
        let Some(language) = language::find(path, first) else {
            return;
        };
        for hunk in &self.hunks {
            let mut now = Reader::new(language);
            // Removed lines go on from what is above them, and lead nowhere.
            let mut before = None;
            for line in &self.lines[hunk.lines.clone()] {
                let reader = match line.side {
                    Side::Old(_) => before.get_or_insert_with(|| now.clone()),
                    Side::New(_) => &mut now,
                    Side::Both { .. } => {
                        before = None;
                        &mut now
                    }
                };
                if take(reader.read(&line.text, languages)).is_break() {
                    return;
                }
            }
        }
    }
}

/// Goes through lines of code from top to bottom.
#[derive(Clone)]
struct Reader {
    state: ParseState,
    scopes: ScopeStack,
}

impl Reader {
    fn new(language: &SyntaxReference) -> Self {
        Self {
            state: ParseState::new(language),
            scopes: ScopeStack::new(),
        }
    }

    fn read(&mut self, text: &str, languages: &SyntaxSet) -> Colors {
        let mut colors = Colors::new();
        if text.len() > LONGEST {
            return colors;
        }
        // The descriptions rely on the line break.
        let line = format!("{text}\n");
        let Ok(changes) = self.state.parse_line(&line, languages) else {
            return colors;
        };
        let mut from = 0;
        for (at, change) in changes {
            // The line break itself is not drawn.
            let at = at.min(text.len());
            add(&mut colors, from..at, &self.scopes);
            from = at;
            // Fails if a description ends more than it began, and then changes nothing.
            let _ = self.scopes.apply(&change);
        }
        add(&mut colors, from..text.len(), &self.scopes);
        colors
    }
}

fn add(colors: &mut Colors, part: Range<usize>, scopes: &ScopeStack) {
    if part.is_empty() {
        return;
    }
    let Some(token) = Token::of(&scopes.scopes) else {
        return;
    };
    match colors.last_mut() {
        Some((last, same)) if last.end == part.start && *same == token => last.end = part.end,
        _ => colors.push((part, token)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::sheet;
    use super::*;

    fn all(sheet: &Sheet, name: &str) -> Vec<Colors> {
        let mut all = Vec::new();
        sheet.colors(&RepoPath::parse(name).unwrap(), |colors| {
            all.push(colors);
            ControlFlow::Continue(())
        });
        all
    }

    /// What is coloured in a line.
    fn seen(sheet: &Sheet, name: &str, line: usize) -> Vec<(String, Token)> {
        let text = &sheet.lines[line].text;
        let colors = all(sheet, name).swap_remove(line).into_iter();
        colors
            .map(|(part, token)| (text[part].to_owned(), token))
            .collect()
    }

    #[test]
    fn parts_of_code_are_told_apart() {
        let sheet = sheet("@@ -5 +5 @@\n fn add(a: u8) { \"x\" } // 1\n");
        let seen = seen(&sheet, "src/a.rs", 0);
        let has = |text: &str, token| seen.contains(&(text.to_owned(), token));
        assert!(has("fn", Token::Keyword), "{seen:?}");
        assert!(has("add", Token::Function), "{seen:?}");
        assert!(has("u8", Token::Type), "{seen:?}");
        assert!(has("\"x\"", Token::Text), "{seen:?}");
        assert!(has("// 1", Token::Comment), "{seen:?}");
    }

    #[test]
    fn removed_lines_do_not_colour_what_follows() {
        let sheet = sheet("@@ -5,4 +5,3 @@\n a\n-/* open\n-1\n+\"2\"\n b\n");
        assert_eq!(seen(&sheet, "a.c", 2), [("1".to_owned(), Token::Comment)]);
        assert_eq!(seen(&sheet, "a.c", 3), [("\"2\"".to_owned(), Token::Text)]);
        assert_eq!(seen(&sheet, "a.c", 4), []);
    }

    #[test]
    fn it_can_be_stopped() {
        let sheet = sheet("@@ -5,2 +5,2 @@\n a\n b\n");
        assert_eq!(all(&sheet, "a.c").len(), 2);
        assert_eq!(all(&sheet, "a.unheard-of").len(), 0);
        let mut taken = 0;
        sheet.colors(&RepoPath::parse("a.c").unwrap(), |_| {
            taken += 1;
            ControlFlow::Break(())
        });
        assert_eq!(taken, 1);
    }
}
