//! Guesses the language of a file, for its colours.
//!
//! The highlighter knows languages by the endings of their files, and by whole
//! names such as `Makefile`. So this is only about files whose name says too
//! little or something else.

use onyx_core::AbsPath;

/// Names and endings that the highlighter does not know, or takes for something
/// else, and what it calls their language.
const KNOWN: [(&str, &str); 19] = [
    ("cargo.lock", "toml"),
    ("cmakelists.txt", "cmake"),
    ("dockerfile", "dockerfile"),
    ("poetry.lock", "toml"),
    ("automount", "ini"),
    ("conf", "ini"),
    ("desktop", "ini"),
    ("jsonc", "json"),
    ("jsonl", "json"),
    ("mount", "ini"),
    ("network", "ini"),
    ("path", "ini"),
    ("service", "ini"),
    ("socket", "ini"),
    ("svg", "xml"),
    ("target", "ini"),
    ("theme", "ini"),
    ("timer", "ini"),
    ("zsh", "bash"),
];

/// The language of a file, as the highlighter calls it. It may be one that the
/// highlighter does not know, which then shows plain text.
#[must_use]
pub fn language(path: &AbsPath, text: &str) -> Option<String> {
    let name = path.name()?.display().to_string().to_lowercase();
    let known = |wanted: &str| {
        let mut known = KNOWN.iter();
        known.find_map(|(name, language)| (*name == wanted).then(|| (*language).to_owned()))
    };
    if let Some(language) = known(&name) {
        return Some(language);
    }
    // A dot in front only hides the file.
    match name.trim_start_matches('.').rsplit_once('.') {
        Some((_, ending)) => known(ending).or_else(|| Some(ending.to_owned())),
        None => interpreter(text).or(Some(name)),
    }
}

/// The program that a script names in its first line.
fn interpreter(text: &str) -> Option<String> {
    let line = text.lines().next()?.strip_prefix("#!")?;
    let mut words = line.split_whitespace();
    let program = words.next()?.rsplit('/').next()?;
    let program = match program {
        // Options of `env` begin with a dash.
        "env" => words.find(|word| !word.starts_with('-'))?,
        _ => program,
    };
    // `python3.12` is Python.
    let program = program.trim_end_matches(|char: char| char.is_ascii_digit() || char == '.');
    Some(match program {
        "sh" | "zsh" | "dash" | "ksh" => "bash".to_owned(),
        "node" | "deno" | "bun" => "javascript".to_owned(),
        _ => program.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_first_lines_tell_the_language() {
        for (name, text, wanted) in [
            ("main.rs", "", "rs"),
            ("archive.tar.PY", "", "py"),
            ("Cargo.lock", "", "toml"),
            ("sshd.service", "", "ini"),
            ("Makefile", "", "makefile"),
            (".bashrc", "", ".bashrc"),
            ("run", "#!/usr/bin/env -S python3.12 -u\n", "python"),
            ("run", "#! /bin/sh", "bash"),
            ("run", "#!", "run"),
        ] {
            let path = AbsPath::parse(std::env::temp_dir().join(name)).unwrap();
            assert_eq!(language(&path, text).as_deref(), Some(wanted), "{name}");
        }
    }
}
