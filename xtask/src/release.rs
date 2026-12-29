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

    let subjects = match last_tag()? {
        Some(tag) => Some(git(&[
            "log",
            "--no-merges",
            "--format=%s",
            &format!("{tag}..HEAD"),
        ])?),
        None => None,
    };
    let date = jiff::ZonedDateTime::now().date().to_string();
    let changes = notes::changes(subjects.as_deref());
    let changelog = notes::release(&read("CHANGELOG.md")?, new, &date, &changes)?;

    write("CHANGELOG.md", &changelog)?;
    write("Cargo.toml", &version::set(&manifest, new)?)?;
    // Only our own crates change in the lock file.
    let status = Command::new(env!("CARGO"))
        .args(["update", "--workspace", "--quiet"])
        .current_dir(root())
        .status()?;
    ensure!(status.success(), "Cargo.lock could not be updated");
    println!("{new}");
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
