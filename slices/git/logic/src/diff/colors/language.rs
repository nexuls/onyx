//! Finds the description of a language by the name of a file.

use std::sync::LazyLock;

use syntect::parsing::{SyntaxReference, SyntaxSet};

use crate::RepoPath;

/// Unpacked on first use, which takes a moment.
static LANGUAGES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

/// Endings that no description names, and a known one that is close.
const LIKE: [(&str, &str); 10] = [
    ("conf", "ini"),
    ("desktop", "ini"),
    ("jsonc", "json"),
    ("jsonl", "json"),
    ("lock", "toml"),
    ("service", "ini"),
    ("svg", "xml"),
    ("timer", "ini"),
    ("wxs", "xml"),
    ("zsh", "sh"),
];

pub(super) fn all() -> &'static SyntaxSet {
    &LANGUAGES
}

/// The language of a file. Its first line can help, if it is known.
pub(super) fn find(path: &RepoPath, first_line: &str) -> Option<&'static SyntaxReference> {
    let name = path.as_path().file_name()?.to_string_lossy().to_lowercase();
    let known = |ending: &str| LANGUAGES.find_syntax_by_extension(ending);
    // Some have a name for the whole file, such as `Makefile`.
    let ending = || name.rsplit_once('.').map(|(_, ending)| ending);
    let like = || {
        let ending = ending()?;
        let (_, like) = LIKE.iter().find(|(name, _)| *name == ending)?;
        known(like)
    };
    known(&name)
        .or_else(|| known(ending()?))
        .or_else(like)
        .or_else(|| LANGUAGES.find_syntax_by_first_line(first_line))
        .filter(|language| language.name != "Plain Text")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_first_lines_tell_the_language() {
        for (name, first, wanted) in [
            ("src/main.rs", "", Some("Rust")),
            ("Makefile", "", Some("Makefile")),
            ("A.PY", "", Some("Python")),
            ("Cargo.lock", "", Some("TOML")),
            ("a.svg", "", Some("XML")),
            ("run", "#!/usr/bin/env python3", Some("Python")),
            ("run", "", None),
            ("a.txt", "", None),
        ] {
            let found = find(&RepoPath::parse(name).unwrap(), first);
            assert_eq!(found.map(|found| &*found.name), wanted, "{name}");
        }
    }
}
