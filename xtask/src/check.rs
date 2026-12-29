//! `cargo xtask check`: the checks that must pass before work is finished.
//!
//! The quickest checks run first, so a small mistake is reported in a second
//! and not after a long build. The cargo steps run one after another because
//! they would only wait for each other's build lock.

use std::process::Command;

use anyhow::{Context as _, Result, ensure};

use crate::rules::{self, Repo};

/// How much to check.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// The whole workspace, as CI does.
    Everything,
    /// Skip crates that depend on GPUI, for a short loop while writing logic.
    WithoutUi,
}

/// Which crates to test.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// Those without GPUI.
    Logic,
    /// Those with GPUI.
    Interface,
}

/// Runs the tests of one part to the end, so that one run tells of every failure.
///
/// CI needs the parts on Windows and macOS, where not all of the interface works yet.
pub(crate) fn test(part: Part) -> Result<()> {
    let ui = Repo::load()?.packages_using_gpui();
    let mut packages = Vec::new();
    if part == Part::Logic {
        packages.push("--workspace".to_owned());
    }
    let flag = match part {
        Part::Logic => "--exclude",
        Part::Interface => "--package",
    };
    packages.extend(ui.into_iter().flat_map(|name| [flag.to_owned(), name]));
    cargo("tests", &["test", "--no-fail-fast"], &packages)
}

/// Runs every check, stopping at the first that fails.
pub(crate) fn run(scope: Scope) -> Result<()> {
    let repo = Repo::load()?;
    step("rules");
    rules::run(&repo)?;

    cargo("format", &["fmt", "--all", "--check"], &[])?;

    let mut packages = vec!["--workspace".to_owned()];
    if scope == Scope::WithoutUi {
        for name in repo.packages_using_gpui() {
            packages.extend(["--exclude".to_owned(), name]);
        }
    }
    cargo(
        "clippy",
        &["clippy", "--all-targets"],
        &with(&packages, &["--", "-D", "warnings"]),
    )?;
    cargo("tests", &["test"], &packages)?;

    if scope == Scope::WithoutUi {
        println!("\npassed, but the UI crates were skipped (--fast)");
    } else {
        println!("\nall checks passed");
    }
    Ok(())
}

fn with(packages: &[String], extra: &[&str]) -> Vec<String> {
    packages
        .iter()
        .cloned()
        .chain(extra.iter().map(ToString::to_string))
        .collect()
}

fn step(name: &str) {
    println!("==> {name}");
}

fn cargo(name: &str, args: &[&str], more: &[String]) -> Result<()> {
    step(name);
    let status = Command::new(env!("CARGO"))
        .args(args)
        .args(more)
        .status()
        .with_context(|| format!("could not start cargo for {name}"))?;
    ensure!(status.success(), "{name} failed");
    Ok(())
}
