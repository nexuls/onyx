//! The repository rules a program can check, each in its own module.
//!
//! Every rule is a plain function from text to [`Violation`]s, so its tests need
//! no files. This module gathers the input and prints the result.

mod hooks;
mod layers;
mod links;
mod source;

use std::fmt;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use cargo_metadata::{Metadata, MetadataCommand};

/// One broken rule, and where.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Violation {
    place: String,
    problem: String,
}

impl Violation {
    fn new(place: impl fmt::Display, problem: impl Into<String>) -> Self {
        Self {
            place: place.to_string(),
            problem: problem.into(),
        }
    }
}

/// The repository, as cargo describes it.
pub(crate) struct Repo {
    root: PathBuf,
    metadata: Metadata,
}

impl Repo {
    /// Reads the workspace this program was built from.
    pub(crate) fn load() -> Result<Self> {
        let metadata = MetadataCommand::new()
            .manifest_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../Cargo.toml"))
            .no_deps()
            .exec()
            .context("could not read the workspace")?;
        Ok(Self {
            root: metadata.workspace_root.clone().into(),
            metadata,
        })
    }

    /// Workspace crates that need GPUI to build.
    pub(crate) fn packages_using_gpui(&self) -> Vec<String> {
        layers::members(&self.metadata, &self.root)
            .into_iter()
            .filter(|member| member.layer.is_some_and(layers::Layer::may_use_gpui))
            .map(|member| member.name)
            .collect()
    }
}

/// Checks every rule and prints all violations, not only the first.
pub(crate) fn run(repo: &Repo) -> Result<()> {
    let mut violations = layers::check(&layers::members(&repo.metadata, &repo.root));
    violations.extend(hooks::check(&repo.root));

    for folder in ["app", "foundation", "slices", "xtask"] {
        for path in files(&repo.root.join(folder), "rs")? {
            violations.extend(source::check(&relative(repo, &path), &read(&path)?));
        }
    }
    let mut documents = files(&repo.root.join(".agents"), "md")?;
    documents.push(repo.root.join("AGENTS.md"));
    for path in documents {
        violations.extend(links::check(
            &relative(repo, &path),
            &read(&path)?,
            |target| {
                let target = repo.root.join(target);
                if target.is_dir() {
                    Some(String::new())
                } else {
                    read(&target).ok()
                }
            },
        ));
    }

    if violations.is_empty() {
        return Ok(());
    }
    for Violation { place, problem } in &violations {
        println!("{place}: {problem}");
    }
    bail!("{} rule violation(s)", violations.len())
}

fn relative(repo: &Repo, path: &Path) -> PathBuf {
    path.strip_prefix(&repo.root).unwrap_or(path).to_path_buf()
}

fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("could not read {}", path.display()))
}

/// Every file with the extension below a folder, or none if it does not exist.
fn files(folder: &Path, extension: &str) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(folder) = pending.pop() {
        if !folder.exists() {
            continue;
        }
        for entry in folder.read_dir()? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|found| found == extension) {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}
