//! Rule: links between our documents lead somewhere.
//!
//! The documents in `.agents` rely on links instead of repeating facts, so a
//! broken link loses information. Web addresses are not checked, because a
//! check that needs the network fails for reasons unrelated to the change.

use std::path::{Component, Path, PathBuf};

use super::Violation;

/// Checks one document. `read` returns the text of a target, given its path from
/// the repository root, or `None` when it does not exist.
pub(super) fn check(
    document: &Path,
    text: &str,
    read: impl Fn(&Path) -> Option<String>,
) -> Vec<Violation> {
    let folder = document.parent().unwrap_or(Path::new(""));
    let mut violations = Vec::new();
    for link in links(text) {
        if link.contains("://") || link.starts_with("mailto:") {
            continue;
        }
        let (path, anchor) = link.split_once('#').unwrap_or((link, ""));
        let target = if path.is_empty() {
            document.to_path_buf()
        } else {
            resolve(&folder.join(path))
        };
        let found = match read(&target) {
            None => false,
            Some(_) if anchor.is_empty() => true,
            Some(text) => headings(&text).any(|heading| heading == anchor),
        };
        if !found {
            violations.push(Violation::new(
                document.display(),
                format!("broken link: {link}"),
            ));
        }
    }
    violations
}

/// Link targets outside code, where `](` could be ordinary text.
fn links(text: &str) -> impl Iterator<Item = &str> {
    prose(text).flat_map(|line| {
        // Every second piece between backticks is inline code.
        line.split('`').step_by(2).flat_map(|part| {
            part.split("](")
                .skip(1)
                .filter_map(|rest| rest.split_once(')').map(|(link, _)| link))
        })
    })
}

/// Lines outside fenced code blocks.
fn prose(text: &str) -> impl Iterator<Item = &str> {
    let mut in_code = false;
    text.lines().filter(move |line| {
        let fence = line.trim_start().starts_with("```");
        in_code ^= fence;
        !in_code && !fence
    })
}

/// Heading anchors, spelled the way GitHub does.
fn headings(text: &str) -> impl Iterator<Item = String> {
    prose(text)
        .filter(|line| line.starts_with('#'))
        .map(|line| {
            line.trim_start_matches('#')
                .trim()
                .to_lowercase()
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                .map(|c| if c == ' ' { '-' } else { c })
                .collect()
        })
}

/// Resolves `..` in a path that starts at the repository root.
fn resolve(path: &Path) -> PathBuf {
    let mut resolved = PathBuf::new();
    for component in path.components() {
        if component == Component::ParentDir {
            resolved.pop();
        } else {
            resolved.push(component);
        }
    }
    resolved
}

#[cfg(test)]
mod tests {
    use super::*;

    fn broken(text: &str) -> usize {
        check(Path::new("docs/a.md"), text, |path| {
            (path == Path::new("b.md")).then(|| "# M1: Browse files\n".to_owned())
        })
        .len()
    }

    #[test]
    fn links_must_reach_a_file_and_a_heading() {
        assert_eq!(broken("[b](../b.md) and [b](../b.md#m1-browse-files)"), 0);
        assert_eq!(broken("[b](b.md)"), 1);
        assert_eq!(broken("[b](../b.md#missing)"), 1);
    }

    #[test]
    fn code_and_web_addresses_are_ignored() {
        assert_eq!(broken("`[x](nowhere)` [web](https://example.com)"), 0);
        assert_eq!(broken("```\n[x](nowhere)\n```\n[y](nowhere)"), 1);
    }
}
