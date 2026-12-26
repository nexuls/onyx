//! Rules for Rust files: a header comment, a limit on length, and one way to make
//! buttons.

use std::path::Path;

use super::Violation;

/// The limit from AGENTS.md. The aim is 200.
const MAX_LINES: usize = 300;

/// The only file that takes buttons straight from GPUI Kit, where they are too small.
const BUTTONS: &str = "foundation/ui/src/components/button.rs";

pub(super) fn check(path: &Path, text: &str) -> Vec<Violation> {
    let mut violations = Vec::new();
    let header = text
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("//!"));
    if header.is_none_or(|header| header.trim().is_empty()) {
        violations.push(Violation::new(
            path.display(),
            "must start with a `//!` comment that says what the file owns and why",
        ));
    }
    let lines = text.lines().count();
    if lines > MAX_LINES {
        violations.push(Violation::new(
            path.display(),
            format!("has {lines} lines; split it by concept (the limit is {MAX_LINES})"),
        ));
    }
    let is_ui = !path.starts_with("xtask") && path != Path::new(BUTTONS);
    if is_ui && text.contains("Button::new(") {
        violations.push(Violation::new(
            path.display(),
            "makes a button of its own; use `icon_button` or `word_button` of `onyx-ui`",
        ));
    }
    violations
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problems(text: &str) -> usize {
        check(Path::new("a.rs"), text).len()
    }

    #[test]
    fn a_header_is_required() {
        assert_eq!(problems("//! Owns a thing.\nfn a() {}\n"), 0);
        for text in [
            "",
            "fn a() {}\n",
            "// not a doc comment\n",
            "//!\n",
            "\n//! Late.\n",
        ] {
            assert_eq!(problems(text), 1, "{text:?}");
        }
    }

    #[test]
    fn buttons_come_from_one_place() {
        let text = "//! Owns a thing.\nfn a() { Button::new(1) }\n";
        assert_eq!(check(Path::new("slices/a/ui/src/a.rs"), text).len(), 1);
        assert_eq!(check(Path::new(BUTTONS), text).len(), 0);
    }

    #[test]
    fn long_files_are_refused() {
        let file = |lines| format!("//! Owns a thing.\n{}", "\n".repeat(lines - 1));
        assert_eq!(problems(&file(MAX_LINES)), 0);
        assert_eq!(problems(&file(MAX_LINES + 1)), 1);
    }
}
