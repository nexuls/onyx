//! [`Office`]: the installed `LibreOffice`, which turns office documents into PDFs without a
//! window ([0017](../../../.agents/decisions/0017-libreoffice.md)).
//!
//! Documents come from anywhere, and `LibreOffice` is large. So it gets a profile that is new
//! each time and allows no macros. On Linux `bwrap` also locks it in, if that is installed:
//! it then sees programs, fonts and one folder, and neither the network nor other files. The
//! same holds for the one from Flatpak.

use std::ffi::OsString;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};

use crate::confined::font_folders;
use crate::lock_in::{SEEN, can_lock_in, in_path, world};

mod flatpak;
#[cfg(test)]
mod tests;

/// Nothing in a document may run, or bring something from elsewhere.
const SETTINGS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry">
<item oor:path="/org.openoffice.Office.Common/Security/Scripting">
<prop oor:name="DisableMacrosExecution" oor:op="fuse"><value>true</value></prop>
<prop oor:name="DisableActiveContent" oor:op="fuse"><value>true</value></prop>
<prop oor:name="BlockUntrustedRefererLinks" oor:op="fuse"><value>true</value></prop>
<prop oor:name="MacroSecurityLevel" oor:op="fuse"><value>3</value></prop>
</item>
</oor:items>
"#;

/// The room of a conversion, as the locked in program sees it.
const INSIDE: &str = "/work";

/// Where it lives there, so that it finds the fonts of the user.
const HOME: &str = "/home/user";

/// The installed `LibreOffice`.
#[derive(Clone, Debug)]
pub struct Office(Starter);

/// What has to be started.
#[derive(Clone, Debug)]
enum Starter {
    /// The program itself.
    Program(PathBuf),
    /// `flatpak`, which has it.
    Flatpak(PathBuf),
}

/// One document that shall become a PDF.
#[derive(Clone, Copy, Debug)]
pub struct Conversion<'a> {
    /// A new folder that nobody else uses. The PDF comes into it, as [`Office::RESULT`] says.
    pub room: &'a Path,
    /// The name of the document in this folder.
    pub document: &'a str,
    /// What is made of it, in the words of `--convert-to`.
    pub filter: &'a str,
}

/// A conversion that goes on. Dropping it ends it.
#[derive(Debug)]
pub struct Converting(Child);

impl Office {
    /// The folder in the room of a conversion that gets the PDF, under the name of the document.
    pub const RESULT: &'static str = "out";

    /// Looks for it. Blocks for a moment.
    #[must_use]
    pub fn installed() -> Option<Self> {
        let mut places = usual_places().into_iter();
        let program = places.find(|place| {
            // A snap may not read the folder that we give it.
            let real = place.canonicalize().ok();
            real.is_some_and(|real| real.is_file() && !real.ends_with("snap"))
        });
        let flatpak = || {
            let mut places = in_path("flatpak").into_iter();
            let program = places.find(|place| place.is_file())?;
            flatpak::is_installed().then_some(Starter::Flatpak(program))
        };
        program.map(Starter::Program).or_else(flatpak).map(Self)
    }

    /// Begins to make a PDF.
    ///
    /// # Errors
    ///
    /// Fails when the program does not start, or the room cannot be written to.
    pub fn convert(&self, conversion: Conversion<'_>) -> io::Result<Converting> {
        let Conversion {
            room,
            document,
            filter,
        } = conversion;
        write_settings(room)?;
        let (mut command, seen) = match &self.0 {
            Starter::Flatpak(flatpak) => (flatpak::locked_in(flatpak, room), room.to_path_buf()),
            Starter::Program(program) => match locked_in(program, room) {
                Some(command) => (command, PathBuf::from(INSIDE)),
                None => (Command::new(program), room.to_path_buf()),
            },
        };
        let mut profile = OsString::from("-env:UserInstallation=");
        profile.push(address(&seen.join("profile")));
        command
            .arg(profile)
            .args(["--headless", "--norestore", "--nolockcheck"])
            .args(["--convert-to", filter, "--outdir"])
            .arg(seen.join(Self::RESULT))
            .arg(seen.join(document))
            // Otherwise it may ask the desktop how windows look.
            .env("SAL_USE_VCLPLUGIN", "svp")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // It starts programs of its own, which have to end with it.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        command.spawn().map(Converting)
    }
}

/// The program in a world that has only what it needs. `None` where that is not possible.
fn locked_in(program: &Path, room: &Path) -> Option<Command> {
    let real = program.canonicalize().ok()?;
    if !can_lock_in() || !SEEN.iter().any(|seen| real.starts_with(seen)) {
        return None;
    }
    let mut command = world();
    command
        .args(["--setenv", "HOME", HOME])
        .args(["--setenv", "SAL_USE_VCLPLUGIN", "svp"]);
    // Tells how numbers and dates are written.
    for name in ["LANG", "LC_ALL"] {
        if let Some(value) = std::env::var_os(name) {
            command.args(["--setenv", name]).arg(value);
        }
    }
    command.args(["--dir", HOME]);
    let home = std::env::home_dir();
    for folder in font_folders() {
        let own = home
            .as_ref()
            .and_then(|home| folder.strip_prefix(home).ok());
        if let Some(own) = own {
            command.arg("--ro-bind-try").arg(&folder);
            command.arg(Path::new(HOME).join(own));
        }
    }
    command.arg("--bind").arg(room).args([INSIDE, "--"]);
    command.arg(real);
    Some(command)
}

impl Converting {
    /// How it ended, or `None` while it goes on.
    ///
    /// # Errors
    ///
    /// Returns the error of the operating system.
    pub fn ended(&mut self) -> io::Result<Option<ExitStatus>> {
        self.0.try_wait()
    }
}

impl Drop for Converting {
    fn drop(&mut self) {
        // Once it was waited for, its number may belong to somebody else.
        if !matches!(self.0.try_wait(), Ok(None)) {
            return;
        }
        end_all(&self.0);
        // Fails when it has ended, which is fine.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(unix)]
fn end_all(child: &Child) {
    use rustix::process::{Pid, Signal, kill_process_group};
    if let Some(group) = i32::try_from(child.id()).ok().and_then(Pid::from_raw) {
        let _ = kill_process_group(group, Signal::KILL);
    }
}

#[cfg(windows)]
fn end_all(child: &Child) {
    let mut end = Command::new("taskkill");
    end.args(["/T", "/F", "/PID", &child.id().to_string()]);
    crate::without_console(&mut end);
    let _ = end.stdout(Stdio::null()).stderr(Stdio::null()).status();
}

fn usual_places() -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        return vec!["/Applications/LibreOffice.app/Contents/MacOS/soffice".into()];
    }
    if cfg!(target_os = "windows") {
        let folders = ["ProgramFiles", "ProgramFiles(x86)"];
        let folders = folders.into_iter().filter_map(std::env::var_os);
        let program = |folder| PathBuf::from(folder).join("LibreOffice\\program\\soffice.exe");
        return folders.map(program).collect();
    }
    ["soffice", "libreoffice"]
        .into_iter()
        .flat_map(in_path)
        .collect()
}

fn write_settings(room: &Path) -> io::Result<()> {
    let folder = room.join("profile").join("user");
    std::fs::DirBuilder::new().recursive(true).create(&folder)?;
    let file = folder.join("registrymodifications.xcu");
    let mut file = std::fs::File::create_new(file)?;
    file.write_all(SETTINGS.as_bytes())
}

/// The address of a folder whose name is ours, apart from where temporary files are.
fn address(folder: &Path) -> OsString {
    let text = folder.to_string_lossy().replace('\\', "/");
    let mut address = String::from(if text.starts_with('/') {
        "file://"
    } else {
        "file:///"
    });
    for letter in text.chars() {
        match letter {
            ' ' => address.push_str("%20"),
            '%' => address.push_str("%25"),
            '#' => address.push_str("%23"),
            letter => address.push(letter),
        }
    }
    address.into()
}
