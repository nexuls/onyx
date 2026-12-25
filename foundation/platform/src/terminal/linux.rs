//! The terminals of Linux and its relatives.

use super::{AbsPath, OsStr, OsString, Way, way};

/// Tried in this order: what the system was set up with, then those that come
/// with a desktop, then those that people install themselves.
const KNOWN: [&str; 14] = [
    "xdg-terminal-exec",
    "x-terminal-emulator",
    "ptyxis",
    "kgx",
    "gnome-terminal",
    "konsole",
    "xfce4-terminal",
    "ghostty",
    "kitty",
    "alacritty",
    "wezterm",
    "foot",
    "urxvt",
    "xterm",
];

pub(super) fn ways(wanted: Option<OsString>, folder: &AbsPath) -> Vec<Way> {
    let wanted = wanted.filter(|wanted| !wanted.is_empty());
    let known = KNOWN.iter().map(OsString::from);
    let programs = wanted.into_iter().chain(known);
    programs.map(|program| told(&program, folder)).collect()
}

/// Most terminals begin in the folder they are started in. Some hand the wish
/// to a process that already runs somewhere else, so they are told.
fn told(program: &OsStr, folder: &AbsPath) -> Way {
    let path = folder.as_path().as_os_str();
    let name = std::path::Path::new(program).file_name();
    let glued = |option: &str| {
        let mut option = OsString::from(option);
        option.push(path);
        option
    };
    let word = OsStr::new;
    match name.and_then(OsStr::to_str) {
        Some("gnome-terminal" | "ghostty" | "kgx" | "xfce4-terminal") => {
            way(program, &[&glued("--working-directory=")])
        }
        Some("ptyxis") => way(program, &[word("--new-window"), word("-d"), path]),
        Some("konsole") => way(program, &[word("--workdir"), path]),
        Some("wezterm") => way(program, &[word("start"), word("--cwd"), path]),
        _ => way(program, &[]),
    }
}
