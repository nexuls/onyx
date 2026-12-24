//! Rule: the commit hook is enabled in this clone.
//!
//! Git never enables hooks from a repository by itself, for good security
//! reasons. Without this check a new clone would silently have no hook. CI is
//! exempt: it makes no commits and checks messages with `cargo xtask commits`.

use std::path::Path;
use std::process::Command;

use super::Violation;

const EXPECTED: &str = ".githooks";

pub(super) fn check(root: &Path) -> Option<Violation> {
    if std::env::var_os("CI").is_some() {
        return None;
    }
    let output = Command::new("git")
        .current_dir(root)
        .args(["config", "core.hooksPath"])
        .output()
        .ok()?;
    judge(String::from_utf8_lossy(&output.stdout).trim())
}

fn judge(configured: &str) -> Option<Violation> {
    (configured != EXPECTED).then(|| {
        Violation::new(
            "git",
            format!("enable the hooks: git config core.hooksPath {EXPECTED}"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::judge;

    #[test]
    fn the_hook_folder_must_be_configured() {
        assert_eq!(judge(".githooks"), None);
        assert!(judge("").is_some());
        assert!(judge("/somewhere/else").is_some());
    }
}
