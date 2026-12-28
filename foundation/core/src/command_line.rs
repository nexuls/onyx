//! [`CommandLine`]: a program with its arguments, as somebody types it into one field.

use std::fmt;

/// A program and what it is started with. Never empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandLine {
    text: String,
    program: String,
    arguments: Vec<String>,
}

impl CommandLine {
    /// Splits the text at spaces. Quotes keep words together, and nothing else has a
    /// meaning, so a Windows path needs no care. `None` without a program, or if a quote
    /// is never closed.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut words = Vec::new();
        let mut word: Option<String> = None;
        let mut quote = None;
        for letter in text.trim().chars() {
            match quote {
                Some(end) if letter == end => quote = None,
                None if letter == '"' || letter == '\'' => {
                    quote = Some(letter);
                    // An empty argument is one as well.
                    word.get_or_insert_default();
                }
                None if letter.is_whitespace() => words.extend(word.take()),
                Some(_) | None => word.get_or_insert_default().push(letter),
            }
        }
        if quote.is_some() {
            return None;
        }
        words.extend(word);
        let mut words = words.into_iter();
        let program = words.next().filter(|program| !program.is_empty())?;
        Some(Self {
            text: text.trim().to_owned(),
            program,
            arguments: words.collect(),
        })
    }

    /// What to start.
    #[must_use]
    pub fn program(&self) -> &str {
        &self.program
    }

    /// What to start it with.
    #[must_use]
    pub fn arguments(&self) -> &[String] {
        &self.arguments
    }
}

/// The text that was typed.
impl fmt::Display for CommandLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_keep_words_together() {
        let line = CommandLine::parse(r#" kitty --title 'My "files"' "" -e "#).unwrap();
        assert_eq!(line.program(), "kitty");
        assert_eq!(line.arguments(), ["--title", r#"My "files""#, "", "-e"]);
        assert_eq!(line.to_string(), r#"kitty --title 'My "files"' "" -e"#);
        let windows = CommandLine::parse(r#""C:\Program Files\pwsh.exe" -NoLogo"#).unwrap();
        assert_eq!(windows.program(), r"C:\Program Files\pwsh.exe");
    }

    #[test]
    fn nonsense_is_refused() {
        for text in ["", "  ", "''", "fish 'half"] {
            assert_eq!(CommandLine::parse(text), None, "{text:?}");
        }
    }
}
