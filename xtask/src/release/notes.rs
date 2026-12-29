//! What a release tells its users, from the changelog and from the commits.
//!
//! What was written by hand under "Unreleased" comes first. Below it stand the subjects of
//! the commits that users notice. Work on tests, documents and tools is left out.

use std::fmt::Write as _;

use anyhow::{Context as _, Result, ensure};

use super::version::Version;

/// Where changes are written down until the next release.
const UNRELEASED: &str = "## Unreleased";

/// Kinds of commits that users notice, and their heading.
const KINDS: [(&str, &str); 3] = [("feat", "New"), ("fix", "Fixed"), ("perf", "Faster")];

/// A list of the changes from the subjects of commits, newest first. `None` stands for the
/// first release: it would be a list of everything there is.
pub(super) fn changes(subjects: Option<&str>) -> String {
    let commits: Vec<Commit<'_>> = subjects
        .unwrap_or_default()
        .lines()
        .filter_map(Commit::parse)
        .collect();
    let mut text = String::new();
    let mut list = |heading: &str, is_meant: &dyn Fn(&Commit<'_>) -> bool| {
        let lines: Vec<_> = commits
            .iter()
            .filter(|it| is_meant(it))
            .map(Commit::line)
            .collect();
        if !lines.is_empty() {
            let _ = write!(text, "### {heading}\n\n{}\n\n", lines.join("\n"));
        }
    };
    list("Works differently now", &|commit| commit.is_breaking);
    for (kind, heading) in KINDS {
        list(heading, &|commit| {
            commit.kind == kind && !commit.is_breaking
        });
    }
    text.trim_end().to_owned()
}

/// The parts of a subject such as `feat(browse): sort names naturally (BRW-07)`.
struct Commit<'a> {
    kind: &'a str,
    scope: Option<&'a str>,
    is_breaking: bool,
    what: &'a str,
}

impl<'a> Commit<'a> {
    fn parse(subject: &'a str) -> Option<Self> {
        let (head, what) = subject.split_once(": ")?;
        let (head, is_breaking) = match head.strip_suffix('!') {
            Some(head) => (head, true),
            None => (head, false),
        };
        let (kind, scope) = match head.strip_suffix(')').and_then(|head| head.split_once('(')) {
            Some((kind, scope)) => (kind, Some(scope)),
            None => (head, None),
        };
        Some(Self {
            kind,
            scope,
            is_breaking,
            what: without_number(what),
        })
    }

    fn line(&self) -> String {
        match self.scope {
            Some(scope) => format!("- **{scope}:** {}", self.what),
            None => format!("- {}", self.what),
        }
    }
}

/// Our numbers for features, such as `(BRW-07)`, tell users nothing.
fn without_number(what: &str) -> &str {
    let Some((before, number)) = what.strip_suffix(')').and_then(|it| it.rsplit_once(" (")) else {
        return what;
    };
    let is_number = |text: &str| {
        text.trim().split_once('-').is_some_and(|(area, number)| {
            area.len() == 3
                && area.chars().all(|c| c.is_ascii_uppercase())
                && number.chars().all(|c| c.is_ascii_digit())
        })
    };
    if number.split(',').all(is_number) {
        before
    } else {
        what
    }
}

/// The changelog with a section for the new version, made from what was unreleased.
pub(super) fn release(
    changelog: &str,
    version: Version,
    date: &str,
    changes: &str,
) -> Result<String> {
    let (before, after) = changelog
        .split_once(&format!("{UNRELEASED}\n"))
        .with_context(|| format!("CHANGELOG.md has no line {UNRELEASED:?}"))?;
    let end = after.find("\n## ").map_or(after.len(), |at| at + 1);
    let (written, older) = after.split_at(end);
    let notes = [written.trim(), changes.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    ensure!(
        !notes.is_empty(),
        "nothing to tell: no feat, fix or perf since the last release, and nothing under {UNRELEASED:?}"
    );
    let text = format!("{before}{UNRELEASED}\n\n## {version} ({date})\n\n{notes}\n\n{older}");
    Ok(text.trim_end().to_owned() + "\n")
}

/// What the changelog says about one version, without its heading.
pub(super) fn section(changelog: &str, version: Version) -> Result<String> {
    let heading = format!("## {version} (");
    let mut lines = changelog.lines();
    lines
        .find(|line| line.starts_with(&heading))
        .with_context(|| format!("CHANGELOG.md says nothing about {version}"))?;
    let lines: Vec<_> = lines.take_while(|line| !line.starts_with("## ")).collect();
    Ok(lines.join("\n").trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version() -> Version {
        "0.2.0".parse().unwrap()
    }

    #[test]
    fn users_read_what_concerns_them() {
        let subjects = "fix(app): close well\nfeat(browse): sort names (BRW-07)\ndocs: x\n\
            feat(git)!: ask first (GIT-01, GIT-02)\nperf: draw less (twice)\nno commit";
        assert_eq!(
            changes(Some(subjects)),
            "### Works differently now\n\n- **git:** ask first\n\n\
             ### New\n\n- **browse:** sort names\n\n\
             ### Fixed\n\n- **app:** close well\n\n\
             ### Faster\n\n- draw less (twice)"
        );
        assert_eq!(changes(None), "");
    }

    #[test]
    fn a_release_takes_what_was_unreleased() {
        let old = "# Changelog\n\n## Unreleased\n\nBy hand.\n\n## 0.1.0 (2026-01-01)\n\nFirst.\n";
        let new = release(old, version(), "2026-02-02", "### New\n\n- it").unwrap();
        assert_eq!(
            new,
            "# Changelog\n\n## Unreleased\n\n## 0.2.0 (2026-02-02)\n\nBy hand.\n\n\
             ### New\n\n- it\n\n## 0.1.0 (2026-01-01)\n\nFirst.\n"
        );
        assert_eq!(
            section(&new, version()).unwrap(),
            "By hand.\n\n### New\n\n- it"
        );
        assert_eq!(section(&new, "0.1.0".parse().unwrap()).unwrap(), "First.");
        assert!(section(&new, "0.1.1".parse().unwrap()).is_err());
    }

    #[test]
    fn a_release_needs_something_to_tell() {
        let empty = "## Unreleased\n\n## 0.1.0 (2026-01-01)\n\nFirst.\n";
        assert!(release(empty, version(), "2026-02-02", "").is_err());
        assert!(release("# Changelog\n", version(), "2026-02-02", "- it").is_err());
        assert!(release("## Unreleased\n", version(), "2026-02-02", "- it").is_ok());
    }
}
