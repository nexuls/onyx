//! [`Tour`]: something that users do, with an end that is known.
//!
//! Each is a text file in `tours/`. Its lines are commands of the driver, which all have
//! to work, and two of our own that look at the disk: `exists <path>` and `gone <path>`,
//! below the folder that Onyx opened. `@trash` stands for the key that throws away.

use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Result, ensure};

use super::Trouble;
use super::app::{App, Lost};
use super::findings::Finding;
use super::home::Home;

const TOURS: [(&str, &str); 6] = [
    ("tour-files", include_str!("tours/files.txt")),
    (TRASH_TOUR, include_str!("tours/trash.txt")),
    ("tour-previews", include_str!("tours/previews.txt")),
    ("tour-window", include_str!("tours/window.txt")),
    ("tour-archives", include_str!("tours/archives.txt")),
    ("tour-tools", include_str!("tours/tools.txt")),
];

/// Nothing comes back from the trash of the other systems, since it cannot be read there.
const TRASH_TOUR: &str = "tour-trash";
const TRASH_CAN_BE_READ: bool = cfg!(target_os = "linux");

/// Files change in other threads, and a computer for tests can be slow.
const PATIENCE: Duration = Duration::from_secs(10);

const TRASH: &str = if cfg!(target_os = "macos") {
    "secondary-backspace"
} else {
    "delete"
};

pub(super) struct Tour {
    pub(super) name: &'static str,
    steps: Vec<Step>,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Command(String),
    Exists(&'static str),
    Gone(&'static str),
}

/// Every tour there is.
pub(super) fn all() -> Result<Vec<Tour>> {
    TOURS
        .into_iter()
        .filter(|(name, _)| TRASH_CAN_BE_READ || *name != TRASH_TOUR)
        .map(|(name, text)| {
            let steps: Vec<_> = text.lines().filter_map(parse).collect();
            ensure!(!steps.is_empty(), "{name} has no steps");
            Ok(Tour { name, steps })
        })
        .collect()
}

fn parse(line: &'static str) -> Option<Step> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    Some(match line.split_once(' ') {
        Some(("exists", path)) => Step::Exists(path),
        Some(("gone", path)) => Step::Gone(path),
        _ => Step::Command(line.replace("@trash", TRASH)),
    })
}

impl Tour {
    pub(super) fn walk(&self, app: &mut App, home: &Home) -> Result<(), Trouble> {
        let wrong = |what: String| Err(Trouble::Wrong(Finding::Unexpected(what)));
        for step in &self.steps {
            match step {
                Step::Command(command) => match app.ask(command) {
                    Ok(answer) if answer["ok"] == true => {}
                    Ok(answer) => return wrong(format!("`{command}`: {}", answer["error"])),
                    Err(Lost::Ended) => return wrong(format!("the app ended at `{command}`")),
                    Err(Lost::Silent) => return Err(Lost::Silent.into()),
                },
                Step::Exists(path) if !comes_true(|| there(home, path)) => {
                    return wrong(format!("`{path}` is not there"));
                }
                Step::Gone(path) if !comes_true(|| !there(home, path)) => {
                    return wrong(format!("`{path}` is still there"));
                }
                Step::Exists(_) | Step::Gone(_) => {}
            }
        }
        Ok(())
    }
}

fn there(home: &Home, path: &str) -> bool {
    home.files().join(path).symlink_metadata().is_ok()
}

fn comes_true(is_true: impl Fn() -> bool) -> bool {
    let until = Instant::now() + PATIENCE;
    while !is_true() {
        if Instant::now() > until {
            return false;
        }
        thread::sleep(Duration::from_millis(50));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_steps() {
        assert_eq!(parse("  # why"), None);
        assert_eq!(parse(""), None);
        assert_eq!(parse("exists a b.txt"), Some(Step::Exists("a b.txt")));
        assert_eq!(parse("gone x"), Some(Step::Gone("x")));
        assert_eq!(parse("key f2"), Some(Step::Command("key f2".into())));
    }

    #[test]
    fn every_tour_can_be_read() {
        let left_out = usize::from(!TRASH_CAN_BE_READ);
        assert_eq!(all().unwrap().len(), TOURS.len() - left_out);
    }
}
