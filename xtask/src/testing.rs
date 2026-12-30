//! `cargo xtask test`: all tests, and which failures count.
//!
//! On Windows not all of the interface works until M10. Testing the crates with and without
//! GPUI in two runs would tell the failures apart, but cargo then builds most dependencies
//! twice, because each choice of crates needs other features of them. So everything is
//! tested in one run, and the list of failures at its end tells which crates they are in.

use std::io::{BufRead as _, BufReader};
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, bail};

use crate::rules::Repo;

/// Whether failures of the crates with GPUI count.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Interface {
    Counts,
    /// They are shown, but do not fail the run.
    Excused,
}

/// Tests the whole workspace to the end, so that one run tells of every failure.
pub(crate) fn run(interface: Interface) -> Result<()> {
    let mut cargo = Command::new(env!("CARGO"))
        .args(["test", "--locked", "--workspace", "--no-fail-fast"])
        .stderr(Stdio::piped())
        .spawn()
        .context("could not start cargo")?;
    let mut failed = Vec::new();
    if let Some(stderr) = cargo.stderr.take() {
        for line in BufReader::new(stderr).lines() {
            let line = line.context("could not read what cargo says")?;
            eprintln!("{line}");
            failed.extend(failed_package(&line).map(str::to_owned));
        }
    }
    if cargo.wait()?.success() {
        return Ok(());
    }
    if interface == Interface::Excused
        && let Some(excused) = excuse(&failed, &Repo::load()?.packages_using_gpui())
    {
        // GitHub shows such a line on the page of the run.
        println!("::warning::Tests of the interface failed in {excused}");
        return Ok(());
    }
    bail!("tests failed")
}

/// The package in a line of the list at the end, such as ``    `-p onyx-fs --lib` ``.
fn failed_package(line: &str) -> Option<&str> {
    let line = line.trim().strip_prefix("`-p ")?.strip_suffix('`')?;
    line.split(' ').next()
}

/// The packages that failed, if all of them have an excuse. Without any, something else went
/// wrong, for example a crate that does not compile.
fn excuse(failed: &[String], interface: &[String]) -> Option<String> {
    let excused = !failed.is_empty() && failed.iter().all(|name| interface.contains(name));
    excused.then(|| failed.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_at_the_end_names_the_packages() {
        assert_eq!(failed_package("    `-p onyx-fs --lib`"), Some("onyx-fs"));
        assert_eq!(failed_package("    `-p onyx --test a`"), Some("onyx"));
        let earlier = "error: test failed, to rerun pass `-p onyx-fs --lib`";
        assert_eq!(failed_package(earlier), None);
        assert_eq!(failed_package("error: 2 targets failed:"), None);
    }

    #[test]
    fn only_the_interface_is_excused() {
        let names = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        let interface = names(&["onyx", "onyx-git-ui"]);
        let excuse = |failed: &[&str]| excuse(&names(failed), &interface);
        assert_eq!(excuse(&["onyx-git-ui"]), Some("onyx-git-ui".to_owned()));
        assert_eq!(excuse(&["onyx-git-ui", "onyx-git"]), None);
        assert_eq!(excuse(&[]), None);
    }
}
