//! [`Home`]: a home folder that nobody misses, with files that are hard to handle.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::Result;
use tempfile::TempDir;

/// So many files that a list has to scroll.
const MANY: usize = 500;

pub(super) struct Home(TempDir);

impl Home {
    pub(super) fn new() -> Result<Self> {
        let home = Self(tempfile::Builder::new().prefix("onyx-hunt-").tempdir()?);
        for folder in ["config", "data", "cache", "files"] {
            fs::create_dir(home.0.path().join(folder))?;
        }
        // Without one, zsh asks the new user questions instead of taking commands.
        fs::write(home.0.path().join(".zshrc"), "")?;
        fill(&home.files())?;
        Ok(home)
    }

    /// The folder that Onyx opens.
    pub(super) fn files(&self) -> PathBuf {
        self.0.path().join("files")
    }

    /// Makes a program take this for the home of the user, on every system.
    pub(super) fn surround(&self, command: &mut Command) {
        let home = self.0.path();
        for name in ["HOME", "USERPROFILE"] {
            command.env(name, home);
        }
        for (name, folder) in [
            ("XDG_CONFIG_HOME", "config"),
            ("APPDATA", "config"),
            ("XDG_DATA_HOME", "data"),
            ("XDG_CACHE_HOME", "cache"),
            ("LOCALAPPDATA", "cache"),
        ] {
            command.env(name, home.join(folder));
        }
        command.current_dir(home);
    }
}

fn fill(folder: &Path) -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let write = |name: &str, content: &[u8]| fs::write(folder.join(name), content);

    for name in ["empty", "documents/deep/deeper", "many"] {
        fs::create_dir_all(folder.join(name))?;
    }
    for number in 0..MANY {
        write(&format!("many/file {number}.txt"), b"one of many\n")?;
    }
    write(
        "a note.txt",
        "First line\nSecond, with ünïcödé 日本\n".as_bytes(),
    )?;
    write("documents/letter.txt", b"Dear reader\n")?;
    write("empty.txt", b"")?;
    write("table.csv", b"name,size\na,1\n\"b, c\",2\nbroken,\"")?;
    write("bytes.bin", &(0..=255).collect::<Vec<u8>>())?;
    write("long line.txt", "word ".repeat(20_000).as_bytes())?;
    write(&format!("{}.txt", "long name ".repeat(20)), b"")?;
    write(".hidden", b"")?;
    fs::copy(format!("{root}/README.md"), folder.join("page.md"))?;
    let picture = fs::read(format!("{root}/assets/brand/onyx/png/icon-256.png"))?;
    write("picture.png", &picture)?;
    fs::copy(
        format!("{root}/assets/brand/onyx/logo.svg"),
        folder.join("drawing.svg"),
    )?;
    // Files that are not what they say, or end too early.
    write("cut off.png", &picture[..picture.len() / 2])?;
    write("broken.pdf", b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog")?;
    write("broken.zip", b"PK\x03\x04")?;
    // Two texts, and one behind the password "right".
    write("gift.zip", include_bytes!("tours/gift.zip"))?;
    write("locked.7z", include_bytes!("tours/locked.7z"))?;
    // Two texts, packed together.
    write("solid.rar", include_bytes!("tours/solid.rar"))?;
    write("broken.docx", b"PK\x03\x04no")?;
    write("broken.mp4", b"\0\0\0\x18ftypmp42")?;
    write("broken.svg", b"<svg><g></svg>")?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        symlink("documents", folder.join("link to documents"))?;
        symlink("nowhere", folder.join("broken link"))?;
        symlink("loop", folder.join("loop"))?;
        let closed = folder.join("closed");
        fs::create_dir(&closed)?;
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o300))?;
    }
    make_repository(&folder.join("project"))
}

/// A repository with a commit and a change. Without git there is none, and that is fine.
fn make_repository(folder: &Path) -> Result<()> {
    fs::create_dir(folder)?;
    let file = folder.join("code.rs");
    fs::write(&file, "fn main() {}\n")?;
    for args in [
        &["init", "--quiet"][..],
        &["add", "."],
        &[
            "-c",
            "user.name=Hunt",
            "-c",
            "user.email=hunt@example.org",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "-m",
            "First",
        ],
    ] {
        let run = Command::new("git")
            .args(args)
            .current_dir(folder)
            .stderr(Stdio::null())
            .status();
        if !run.is_ok_and(|status| status.success()) {
            println!("  no repository: git did not run");
            break;
        }
    }
    Ok(fs::write(&file, "fn main() {\n    todo();\n}\n")?)
}
