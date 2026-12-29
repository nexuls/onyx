//! `cargo xtask commits <range>`: checks the messages of existing commits.
//!
//! The rules live in one place, `.githooks/commit-msg`. That hook only runs on
//! machines where it was enabled, so CI uses this command to run the same hook
//! over every new commit.

use std::io::Write as _;
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, bail, ensure};

/// Runs the hook over every commit in a range such as `main..HEAD`.
pub(crate) fn run(range: &str) -> Result<()> {
    let hashes = git(&["rev-list", "--reverse", range])?;
    let mut bad = 0;
    for hash in hashes.lines() {
        let message = git(&["log", "-1", "--format=%B", hash])?;
        if let Err(reason) = check(&message) {
            bad += 1;
            println!(
                "{} {}\n  {reason}",
                &hash[..10],
                message.lines().next().unwrap_or_default()
            );
        }
    }
    ensure!(
        bad == 0,
        "{bad} commit message(s) break the git rules in AGENTS.md"
    );
    println!("{} commit message(s) are fine", hashes.lines().count());
    Ok(())
}

/// Passes one message to the hook. The hook reads a file; `/dev/stdin` spares
/// us a temporary one.
fn check(message: &str) -> Result<()> {
    let hook = concat!(env!("CARGO_MANIFEST_DIR"), "/../.githooks/commit-msg");
    let mut child = Command::new("sh")
        .args([hook, "/dev/stdin"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("could not run the commit-msg hook")?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(message.as_bytes())?;
    }
    let output = child.wait_with_output()?;
    if output.status.success() {
        return Ok(());
    }
    bail!(
        "{}",
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .next()
            .unwrap_or("rejected")
    )
}

/// Runs git and returns what it says.
pub(crate) fn git(args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .args(args)
        .output()
        .context("could not run git")?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(String::from_utf8(output.stdout)?.trim_end().to_owned())
}

// The hook is a shell script, which Windows runs only through Git's own shell.
#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::check;

    const GOOD: &str = "feat(browse): sort names (BRW-07)\n\nCompare digits as numbers.\n";

    #[test]
    fn a_good_message_passes() {
        check(GOOD).unwrap();
        check("fix!: change the format\n\nWhy it had to change.").unwrap();
    }

    #[test]
    fn attribution_is_refused_in_any_spelling() {
        for line in [
            "Co-Authored-By: A <a@b>",
            "co-author: A",
            "coauthored-by: A",
            "Generated with X",
        ] {
            assert!(check(&format!("{GOOD}\n{line}\n")).is_err(), "{line}");
            assert!(
                check(&format!("Merge branch 'x'\n\n{line}\n")).is_err(),
                "{line}"
            );
        }
    }

    #[test]
    fn a_missing_body_is_refused() {
        for message in ["feat: x", "feat: x\n\n  \n", "feat: x\n\n# a comment\n"] {
            assert!(check(message).is_err(), "{message:?}");
        }
    }

    #[test]
    fn a_badly_formed_subject_is_refused() {
        for subject in [
            "added stuff",
            "feat x",
            "feat:x",
            "Feat: x",
            "feature: x",
            "",
        ] {
            assert!(check(&format!("{subject}\n\nWhy.")).is_err(), "{subject:?}");
        }
        assert!(check("feat: x\nno blank line").is_err());
    }

    #[test]
    fn merges_made_by_git_pass() {
        check("Merge branch 'feat/tabs'").unwrap();
    }
}
