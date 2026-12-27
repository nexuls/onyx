//! A world for programs that read files which nobody has checked: only the programs and
//! libraries of the system are in it, and neither the network nor files of the user.
//!
//! `bwrap` makes it on Linux, where that is installed. Elsewhere such programs run with the
//! rights of the user.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// Programs and their settings. Not all of these exist everywhere.
pub(crate) const SEEN: [&str; 9] = [
    "/usr",
    "/etc",
    "/opt",
    "/nix",
    "/bin",
    "/lib",
    "/lib32",
    "/lib64",
    "/var/cache/fontconfig",
];

/// Begins a command. More of the world can be added, then `--` and the program.
pub(crate) fn world() -> Command {
    let mut command = Command::new("bwrap");
    command
        .args(["--unshare-all", "--die-with-parent", "--new-session"])
        .args(["--clearenv", "--setenv", "PATH", "/usr/bin:/bin"]);
    for seen in SEEN {
        command.args(["--ro-bind-try", seen, seen]);
    }
    command.args(["--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp"]);
    command
}

/// Some systems have `bwrap`, but do not let it work.
pub(crate) fn can_lock_in() -> bool {
    static CAN: OnceLock<bool> = OnceLock::new();
    *CAN.get_or_init(|| {
        if !cfg!(target_os = "linux") {
            return false;
        }
        let mut trial = Command::new("bwrap");
        trial.args(["--unshare-all", "--ro-bind", "/", "/", "--", "true"]);
        trial.stdin(Stdio::null()).stdout(Stdio::null());
        let ended = trial.stderr(Stdio::null()).status();
        let can = ended.is_ok_and(|status| status.success());
        if !can {
            log::info!("without bwrap, other programs read files with the rights of the user");
        }
        can
    })
}

/// Where a program with this name could be.
pub(crate) fn in_path(name: &str) -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    // Others in the path of a user may be relative.
    let folders = std::env::split_paths(&path).filter(|folder| folder.is_absolute());
    folders.map(|folder| folder.join(name)).collect()
}
