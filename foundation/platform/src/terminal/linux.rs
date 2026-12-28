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
    let programs = programs(wanted);
    programs.map(|program| told(&program, folder)).collect()
}

fn programs(wanted: Option<OsString>) -> impl Iterator<Item = OsString> {
    let wanted = wanted.filter(|wanted| !wanted.is_empty());
    wanted.into_iter().chain(KNOWN.iter().map(OsString::from))
}

/// The ways to run a command in a new terminal, for apps without a window.
pub(super) fn around(wanted: Option<OsString>, command: &[OsString]) -> Vec<Way> {
    let ways = programs(wanted).map(|program| {
        let name = std::path::Path::new(&program).file_name();
        let before: &[&str] = match name.and_then(OsStr::to_str) {
            Some("xdg-terminal-exec") => &[],
            Some("gnome-terminal" | "kgx" | "ptyxis") => &["--"],
            Some("wezterm") => &["start", "--"],
            // Its `-e` takes the whole command as one text.
            Some("xfce4-terminal") => &["-x"],
            _ => &["-e"],
        };
        let before = before.iter().map(OsString::from);
        (program, before.chain(command.iter().cloned()).collect())
    });
    ways.collect()
}

/// Most terminals begin in the folder they are started in. Some hand the wish
/// to a process that already runs somewhere else, so they are told.
pub(super) fn told(program: &OsStr, folder: &AbsPath) -> Way {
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
