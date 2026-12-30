//! [`Version`]: the number of a release, and where the workspace keeps it.

use std::fmt;
use std::str::FromStr;

use anyhow::{Context as _, Result, bail, ensure};

/// Major, minor and patch. We make no versions with more than that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Version(u32, u32, u32);

impl Version {
    /// The next version: a part to raise, or a version that is not older.
    pub(super) fn step(self, step: &str) -> Result<Self> {
        let Self(major, minor, patch) = self;
        Ok(match step {
            "patch" => Self(major, minor, patch + 1),
            "minor" => Self(major, minor + 1, 0),
            "major" => Self(major + 1, 0, 0),
            // The same is allowed, or the first version could never be released.
            exact => {
                let exact = exact.parse()?;
                ensure!(exact >= self, "{exact} is older than {self}");
                exact
            }
        })
    }

    /// The next try of the version after this one, such as `1.2.4-test.2`. As long as this
    /// one was not released, it is about itself. `tags` are all there are.
    ///
    /// Whoever tests gets the release afterwards, whatever number that has: each one that
    /// can follow is newer.
    pub(super) fn next_test(self, tags: &[&str]) -> String {
        let Self(major, minor, patch) = self;
        let meant = if tags.contains(&format!("v{self}").as_str()) {
            Self(major, minor, patch + 1)
        } else {
            self
        };
        let before = format!("v{meant}-test.");
        let numbers = tags.iter().filter_map(|tag| tag.strip_prefix(&before));
        let last = numbers
            .filter_map(|number| number.parse::<u32>().ok())
            .max();
        format!("{meant}-test.{}", last.unwrap_or(0) + 1)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

impl FromStr for Version {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Self> {
        let parts: Vec<u32> = text
            .split('.')
            .map(str::parse)
            .collect::<Result<_, _>>()
            .with_context(|| format!("{text:?} is no version such as 1.2.3"))?;
        let version = match parts[..] {
            [major, minor, patch] => Self(major, minor, patch),
            _ => bail!("{text:?} is no version such as 1.2.3"),
        };
        // Otherwise "01.2.3" would become the tag of "1.2.3".
        ensure!(version.to_string() == text, "write {text:?} as {version}");
        Ok(version)
    }
}

/// The line with the version of all our crates. Those of dependencies are within braces.
fn line(manifest: &str) -> Result<&str> {
    manifest
        .lines()
        .skip_while(|line| *line != "[workspace.package]")
        .find(|line| line.starts_with("version = "))
        .context("Cargo.toml has no version in [workspace.package]")
}

pub(super) fn of_workspace(manifest: &str) -> Result<Version> {
    let line = line(manifest)?;
    line.trim_start_matches("version = ")
        .trim_matches('"')
        .parse()
}

pub(super) fn set(manifest: &str, version: &str) -> Result<String> {
    let line = line(manifest)?;
    Ok(manifest.replacen(line, &format!("version = \"{version}\""), 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_step_resets_the_smaller_parts() {
        let version = Version(1, 2, 3);
        let step = |step| version.step(step).unwrap().to_string();
        assert_eq!(step("patch"), "1.2.4");
        assert_eq!(step("minor"), "1.3.0");
        assert_eq!(step("major"), "2.0.0");
        assert_eq!(step("1.10.0"), "1.10.0");
        assert_eq!(step("1.2.3"), "1.2.3");
    }

    #[test]
    fn tests_are_counted_for_the_version_that_comes_next() {
        let next = |tags: &[&str]| Version(1, 2, 3).next_test(tags);
        assert_eq!(next(&[]), "1.2.3-test.1");
        assert_eq!(next(&["v1.2.3-test.9", "v1.2.3-test.10"]), "1.2.3-test.11");
        assert_eq!(next(&["v1.2.3-test.9", "v1.2.3"]), "1.2.4-test.1");
        assert_eq!(next(&["v1.2.3", "v1.2.4-test.1"]), "1.2.4-test.2");
    }

    #[test]
    fn versions_never_go_back_and_have_one_spelling() {
        for step in [
            "1.2.2", "0.9.9", "", "1.3", "01.3.0", "v2.0.0", "1.3.0-rc", "+2.0.0",
        ] {
            assert!(Version(1, 2, 3).step(step).is_err(), "{step:?}");
        }
    }

    #[test]
    fn only_the_version_of_the_workspace_changes() {
        let text = "[a]\nversion = \"9.9.9\"\n[workspace.package]\nversion = \"0.1.0\"\nb = { version = \"0.1.0\" }\n";
        assert_eq!(of_workspace(text).unwrap(), Version(0, 1, 0));
        let changed = set(text, "0.2.0").unwrap();
        assert_eq!(
            changed,
            text.replace("\nversion = \"0.1.0\"", "\nversion = \"0.2.0\"")
        );
        assert!(of_workspace("version = \"1.0.0\"\n").is_err());
    }
}
