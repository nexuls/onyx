//! [`BranchName`]: a name that git accepts for a branch.
//!
//! The rules are those of `git check-ref-format --branch`. They leave no name that
//! git could take for an option, a range or an older state of a branch. Names need
//! not be text: git keeps the bytes as they were given.

use std::fmt;

/// The name of a branch, without `refs/heads/`. The branch need not exist.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BranchName(Vec<u8>);

/// Git would not accept the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a name for a branch")]
pub struct BranchNameError;

impl BranchName {
    /// Parses a name, from git or typed by the user.
    ///
    /// # Errors
    ///
    /// Fails when git would refuse the name.
    pub fn parse(name: impl AsRef<[u8]>) -> Result<Self, BranchNameError> {
        let name = name.as_ref();
        let has = |part: &[u8]| name.windows(part.len()).any(|window| window == part);
        let forbidden = |byte: &u8| {
            byte.is_ascii_control()
                || matches!(byte, b' ' | b'~' | b'^' | b':' | b'?' | b'*' | b'[' | b'\\')
        };
        let bad_part =
            |part: &[u8]| part.is_empty() || part.starts_with(b".") || part.ends_with(b".lock");
        let refused = name.starts_with(b"-")
            || name.ends_with(b".")
            || name == b"HEAD"
            // Stands for the current branch.
            || name == b"@"
            || has(b"..")
            || has(b"@{")
            || name.iter().any(forbidden)
            || name.split(|byte| *byte == b'/').any(bad_part);
        if refused {
            return Err(BranchNameError);
        }
        Ok(Self(name.to_vec()))
    }

    /// The exact name, for git.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// For people. Bytes that are not text appear as `�`.
impl fmt::Display for BranchName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&String::from_utf8_lossy(&self.0))
    }
}

impl fmt::Debug for BranchName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BranchName({})", self.0.escape_ascii())
    }
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Repo;

    use super::*;

    const GOOD: [&str; 7] = [
        "main",
        "feat/git",
        "a-b_c.d",
        "größe",
        "a@b",
        "@a",
        "refs/heads/a",
    ];
    const BAD: [&str; 24] = [
        "", "-", "--force", "HEAD", "@", "a..b", "a@{1}", "a b", "a~1", "a^", "a:b", "a?", "a*",
        "a[b", "a\\b", "a\nb", "a\u{7f}", "/a", "a/", "a//b", ".a", "a/.b", "a.lock", "a.",
    ];

    #[test]
    fn names_are_kept_exactly() {
        for name in GOOD {
            assert_eq!(BranchName::parse(name).unwrap().as_bytes(), name.as_bytes());
        }
        let not_text = BranchName::parse(b"caf\xE9").unwrap();
        assert_eq!(not_text.to_string(), "caf\u{FFFD}");
    }

    #[test]
    fn names_that_git_misunderstands_are_refused() {
        for name in BAD {
            assert_eq!(BranchName::parse(name), Err(BranchNameError), "{name:?}");
        }
    }

    #[test]
    fn git_agrees() {
        let repo = Repo::new();
        repo.commit("First");
        for name in GOOD.iter().chain(&BAD) {
            // `@` alone is replaced by the name of the current branch here.
            if *name == "@" {
                continue;
            }
            let answer = repo.try_git(&["check-ref-format", "--branch", name]);
            let accepted = answer.status.success();
            assert_eq!(BranchName::parse(name).is_ok(), accepted, "{name:?}");
        }
    }
}
