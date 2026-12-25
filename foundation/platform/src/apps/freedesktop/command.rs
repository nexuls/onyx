//! The command line of an app, with the places where the files go.

use std::ffi::OsString;

use onyx_core::{AbsPath, NonEmpty, percent_encode};

/// The words of a command. No shell ever sees them, so the name of a file cannot
/// become a command.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct CommandLine(Vec<String>);

/// How the files are written.
#[derive(Clone, Copy)]
enum Form {
    Path,
    Address,
}

impl Form {
    fn write(self, file: &AbsPath) -> OsString {
        match self {
            Self::Path => file.as_path().into(),
            Self::Address => format!("file://{}", percent_encode(file.as_path())).into(),
        }
    }
}

impl CommandLine {
    /// Splits a command at its spaces, or returns `None` if it is broken. Quotes
    /// keep a word together, and a backslash in them takes the next letter as it
    /// is.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let mut words = Vec::new();
        let mut word = None::<String>;
        let mut quoted = false;
        let mut letters = text.chars();
        while let Some(letter) = letters.next() {
            match letter {
                '"' => {
                    quoted = !quoted;
                    // Two quotes with nothing between them are a word, too.
                    word.get_or_insert_default();
                }
                '\\' if quoted => word.get_or_insert_default().push(letters.next()?),
                ' ' | '\t' if !quoted => words.extend(word.take()),
                _ => word.get_or_insert_default().push(letter),
            }
        }
        words.extend(word);
        let starts = words.first().is_some_and(|program| !program.is_empty());
        (starts && !quoted).then_some(Self(words))
    }

    /// The program to start.
    pub(super) fn program(&self) -> &str {
        self.0.first().map_or("", String::as_str)
    }

    /// Whether there is a place for files. Other apps would only show their first
    /// window.
    pub(super) fn takes_files(&self) -> bool {
        let codes = ["%f", "%F", "%u", "%U"];
        let mut arguments = self.0.iter().skip(1);
        arguments.any(|word| codes.iter().any(|code| word.contains(code)))
    }

    /// The commands that open these files: one for all of them if the app can do
    /// that, or else one for each.
    pub(super) fn with(&self, files: &NonEmpty<AbsPath>, title: &str) -> Vec<Vec<OsString>> {
        let many = self.0.iter().any(|word| word == "%F" || word == "%U");
        if many {
            return vec![self.fill(&files.iter().collect::<Vec<_>>(), title)];
        }
        let each = files.iter().map(|file| self.fill(&[file], title));
        each.collect()
    }

    fn fill(&self, files: &[&AbsPath], title: &str) -> Vec<OsString> {
        let mut words = Vec::new();
        for word in &self.0 {
            match word.as_str() {
                "%F" => words.extend(files.iter().map(|file| Form::Path.write(file))),
                "%U" => words.extend(files.iter().map(|file| Form::Address.write(file))),
                // An option for the icon, and codes that no longer mean anything.
                "%i" | "%d" | "%D" | "%n" | "%N" | "%v" | "%m" | "%k" => {}
                _ => words.push(replaced(word, files.first().copied(), title)),
            }
        }
        words
    }
}

/// A word with its codes replaced, such as `--open=%f`.
fn replaced(word: &str, file: Option<&AbsPath>, title: &str) -> OsString {
    let mut plain = OsString::new();
    let mut parts = word.split('%');
    plain.push(parts.next().unwrap_or_default());
    while let Some(part) = parts.next() {
        let mut letters = part.chars();
        match (letters.next(), file) {
            // Two of them mean the sign itself, and what follows is plain text.
            (None, _) => {
                plain.push("%");
                plain.push(parts.next().unwrap_or_default());
                continue;
            }
            (Some('f'), Some(file)) => plain.push(Form::Path.write(file)),
            (Some('u'), Some(file)) => plain.push(Form::Address.write(file)),
            (Some('c'), _) => plain.push(title),
            _ => {}
        }
        plain.push(letters.as_str());
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commands(text: &str, files: &[&str]) -> Vec<String> {
        let files = files.iter().map(|file| AbsPath::parse(file).unwrap());
        let files = NonEmpty::from_items(files).unwrap();
        let commands = CommandLine::parse(text).unwrap().with(&files, "An App");
        let shown = commands.iter().map(|command| {
            let words = command.iter().map(|word| word.to_string_lossy());
            words.collect::<Vec<_>>().join("|")
        });
        shown.collect()
    }

    #[test]
    fn files_go_where_the_app_wants_them() {
        for (text, wanted) in [
            ("edit %F", vec!["edit|/a b|/c"]),
            ("web --new %U", vec!["web|--new|file:///a%20b|file:///c"]),
            ("see %f", vec!["see|/a b", "see|/c"]),
            (
                "see --at=%u %i",
                vec!["see|--at=file:///a%20b", "see|--at=file:///c"],
            ),
            (
                r#"env "A=x;y \"z\"" run "" %F -c %c"#,
                vec![r#"env|A=x;y "z"|run||/a b|/c|-c|An App"#],
            ),
            ("half 50%% %F", vec!["half|50%|/a b|/c"]),
        ] {
            assert_eq!(commands(text, &["/a b", "/c"]), wanted, "{text}");
        }
    }

    #[test]
    fn broken_commands_are_refused() {
        for text in ["", "  ", "\"open", "\"\" x"] {
            assert_eq!(CommandLine::parse(text), None, "{text}");
        }
    }

    #[test]
    fn some_apps_take_no_files() {
        let takes = |text| CommandLine::parse(text).unwrap().takes_files();
        assert!(takes("a %u") && takes("a --x=%f"));
        assert!(!takes("a") && !takes("a %i"));
    }
}
