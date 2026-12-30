//! `cargo xtask test`: all tests of the workspace.
//!
//! In one run, also those without GPUI. In two, cargo would build most dependencies twice,
//! because each choice of crates needs other features of them.

use std::process::Command;

use anyhow::{Context as _, Result, ensure};

/// Tests to the end, so that one run tells of every failure.
pub(crate) fn run() -> Result<()> {
    let status = Command::new(env!("CARGO"))
        .args(["test", "--locked", "--workspace", "--no-fail-fast"])
        .status()
        .context("could not start cargo")?;
    ensure!(status.success(), "tests failed");
    Ok(())
}
