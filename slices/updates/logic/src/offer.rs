//! [`Offer`]: a newer version, found in what GitHub tells about our releases.

use onyx_core::ByteSize;
use serde_json::Value;

use crate::{Installed, Trouble, Version};

/// A version that is newer than this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    /// Its number.
    pub version: Version,
    /// Where people can read about it.
    pub page: String,
    /// What replaces this copy, if Onyx can do that by itself.
    pub package: Option<Package>,
}

/// One file of a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub(crate) name: String,
    /// As the server says.
    pub size: ByteSize,
}

/// The names of the files that say what the others have to be.
pub(crate) const SUMS: &str = "SHA256SUMS";
pub(crate) const SIGNATURE: &str = "SHA256SUMS.sig";

/// The newest release in the answer of GitHub, if it is newer than `own`.
pub(crate) fn newest(
    answer: &[u8],
    own: Version,
    installed: &Installed,
    tests: bool,
    page: &str,
) -> Result<Option<Offer>, Trouble> {
    let answer: Value = serde_json::from_slice(answer).map_err(|_| Trouble::NoSense)?;
    let releases = answer.as_array().ok_or(Trouble::NoSense)?.iter();
    // Whatever has another tag is none of ours, or for a time that we do not know yet.
    let ours = releases.filter_map(|release| {
        let tag = release["tag_name"].as_str()?;
        let version: Version = tag.strip_prefix('v')?.parse().ok()?;
        let is_draft = release["draft"].as_bool() == Some(true);
        let is_test = version.is_test() || release["prerelease"].as_bool() == Some(true);
        (!is_draft && (tests || !is_test) && version > own).then_some((version, release))
    });
    let newest = ours.max_by_key(|(version, _)| *version);
    Ok(newest.map(|(version, release)| Offer {
        version,
        page: format!("{page}/v{version}"),
        package: package(release, installed.package(version)),
    }))
}

/// Only if all that is needed is there: older releases have no signature.
fn package(release: &Value, name: Option<String>) -> Option<Package> {
    let name = name?;
    let files = release["assets"].as_array()?;
    let find = |name: &str| files.iter().find(|file| file["name"] == name);
    find(SUMS).and(find(SIGNATURE))?;
    let size = find(&name)?["size"].as_u64()?;
    Some(Package {
        name,
        size: ByteSize::new(size),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn release(tag: &str, prerelease: bool, files: &[&str]) -> Value {
        let files = files.iter().map(|name| json!({"name": name, "size": 7}));
        json!({"tag_name": tag, "draft": false, "prerelease": prerelease,
            "assets": files.collect::<Vec<_>>()})
    }

    fn find(releases: &[Value], own: &str, tests: bool) -> Option<Offer> {
        let answer = serde_json::to_vec(releases).unwrap();
        let own = own.parse().unwrap();
        newest(&answer, own, &Installed::Setup, tests, "https://page").unwrap()
    }

    #[test]
    fn the_newest_counts_and_tests_only_if_they_are_wanted() {
        let mut draft = release("v9.0.0", false, &[]);
        draft["draft"] = true.into();
        let releases = [
            release("v0.2.0", false, &[]),
            release("v0.10.0", false, &[]),
            release("v0.10.1-test.1", true, &[]),
            release("nightly", false, &[]),
            draft,
        ];
        let version = |own, tests| {
            let offer = find(&releases, own, tests);
            offer.map(|offer| offer.version.to_string())
        };
        assert_eq!(version("0.1.0", false).as_deref(), Some("0.10.0"));
        assert_eq!(version("0.1.0", true).as_deref(), Some("0.10.1-test.1"));
        assert_eq!(version("0.10.0", false), None);
        assert_eq!(version("0.10.1-test.1", true), None);
    }

    #[test]
    fn a_package_needs_its_signature() {
        let setup = "onyx-0.2.0-windows-x86_64-setup.exe";
        let package = |files: &[&str]| {
            let offer = find(&[release("v0.2.0", false, files)], "0.1.0", false).unwrap();
            assert_eq!(offer.page, "https://page/v0.2.0");
            offer.package.map(|package| package.name)
        };
        assert_eq!(package(&[setup, SUMS, SIGNATURE]).as_deref(), Some(setup));
        assert_eq!(package(&[setup, SUMS]), None);
        assert_eq!(package(&[SUMS, SIGNATURE]), None);
    }

    #[test]
    fn an_answer_that_is_no_list_makes_no_sense() {
        for answer in ["", "<html>", "{\"message\": \"rate limit\"}"] {
            let own = "0.1.0".parse().unwrap();
            let found = newest(answer.as_bytes(), own, &Installed::Setup, false, "");
            assert!(matches!(found, Err(Trouble::NoSense)), "{answer}");
        }
    }
}
