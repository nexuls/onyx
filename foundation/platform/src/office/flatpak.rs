//! `LibreOffice` as a Flatpak, where the desktop has it only so.
//!
//! By itself it may read all files of the user and use the network. `--sandbox` takes that
//! away, so `bwrap` is not needed around it.

use std::path::{Path, PathBuf};
use std::process::Command;

const ID: &str = "org.libreoffice.LibreOffice";

/// Whether it is installed, for everybody or for this user.
pub(super) fn is_installed() -> bool {
    let own = std::env::var_os("FLATPAK_USER_DIR").map(PathBuf::from);
    let own = own.or_else(|| Some(std::env::home_dir()?.join(".local/share/flatpak")));
    let folders = own.into_iter().chain(["/var/lib/flatpak".into()]);
    let mut starters = folders.map(|folder| folder.join("exports/bin").join(ID));
    // A link that leads nowhere is left when it was removed only half.
    starters.any(|starter| starter.exists())
}

/// It sees its own files, the fonts, and this folder.
pub(super) fn locked_in(flatpak: &Path, room: &Path) -> Command {
    let mut command = Command::new(flatpak);
    let mut folder = std::ffi::OsString::from("--filesystem=");
    folder.push(room);
    command
        .args(["run", "--sandbox", "--die-with-parent"])
        .arg(folder)
        // Otherwise it asks the desktop whether it runs already, and gives up without one.
        .arg("--unset-env=LIBO_FLATPAK")
        .arg("--env=SAL_USE_VCLPLUGIN=svp")
        .arg(ID);
    command
}
