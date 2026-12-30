//! `cargo xtask release`: the number and the notes of a new version.
//!
//! `prepare` changes files and nothing else. The commit, the tag and the upload belong
//! to `.github/workflows/release.yml`, so this can be tried without any harm.

mod notes;
mod version;

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, ensure};

use version::Version;

use crate::commits::git;

/// Raises the version everywhere, writes its notes into the changelog, and prints it.
///
/// `step` is `patch`, `minor`, `major`, or the version itself.
pub(crate) fn prepare(step: &str) -> Result<()> {
    let manifest = read("Cargo.toml")?;
    let old = version::of_workspace(&manifest)?;
    let new = old.step(step)?;
    let taken = git(&["tag", "--list", &format!("v{new}")])?;
    ensure!(taken.is_empty(), "version {new} was released already");

    let date = jiff::ZonedDateTime::now().date().to_string();
    let changes = notes::changes(subjects()?.as_deref());
    let changelog = notes::release(&read("CHANGELOG.md")?, new, &date, &changes)?;

    write("CHANGELOG.md", &changelog)?;
    set_version(&manifest, &new.to_string())?;
    println!("{new}");
    Ok(())
}

fn set_version(manifest: &str, version: &str) -> Result<()> {
    write("Cargo.toml", &version::set(manifest, version)?)?;
    // Only our own crates change in the lock file.
    let status = Command::new(env!("CARGO"))
        .args(["update", "--workspace", "--quiet"])
        .current_dir(root())
        .status()?;
    ensure!(status.success(), "Cargo.lock could not be updated");
    Ok(())
}

/// Those of the commits since the last release, or `None` before the first.
fn subjects() -> Result<Option<String>> {
    last_tag()?
        .map(|tag| git(&["log", "--no-merges", "--format=%s", &format!("{tag}..HEAD")]))
        .transpose()
}

/// Gives the workspace the number of the next test, and prints it. Nothing of it is ever
/// committed to `main`, so the changelog stays as it is.
pub(crate) fn prepare_test() -> Result<()> {
    let manifest = read("Cargo.toml")?;
    let tags = git(&["tag", "--list", "v*"])?;
    let tags: Vec<_> = tags.lines().collect();
    let test = version::of_workspace(&manifest)?.next_test(&tags);
    set_version(&manifest, &test)?;
    println!("{test}");
    Ok(())
}

/// Prints what changed since the last release, for whoever tests the next one.
pub(crate) fn print_test_notes() -> Result<()> {
    println!("**A version for testing.** It had fewer checks than a release.\n");
    println!("{}", notes::changes(subjects()?.as_deref()));
    Ok(())
}

/// Prints what the changelog says about a version.
pub(crate) fn print_notes(version: &str) -> Result<()> {
    let text = notes::section(&read("CHANGELOG.md")?, version.parse()?)?;
    println!("{text}");
    Ok(())
}

/// The newest release that this commit contains, or `None` before the first.
fn last_tag() -> Result<Option<String>> {
    let tags = git(&["tag", "--merged", "HEAD", "--list", "v*"])?;
    let versions = tags
        .lines()
        .filter_map(|tag| tag.strip_prefix('v')?.parse::<Version>().ok());
    Ok(versions.max().map(|version| format!("v{version}")))
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(name: &str) -> Result<String> {
    std::fs::read_to_string(root().join(name)).with_context(|| format!("could not read {name}"))
}

#[allow(
    clippy::disallowed_methods,
    reason = "files of the repository, which git keeps"
)]
fn write(name: &str, text: &str) -> Result<()> {
    std::fs::write(root().join(name), text).with_context(|| format!("could not write {name}"))
}
