//! What went wrong, and the report about it.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use super::app::{Ending, Lost};

/// One thing that went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Finding {
    /// Where the code panicked, and what it said.
    Panic(String),
    /// The app ended, and not because it was asked to.
    Crash(String),
    /// The app did not answer for a long time, or did not quit.
    Frozen,
    /// A tour ended with something else than it should.
    Unexpected(String),
}

impl Finding {
    fn describe(&self) -> String {
        match self {
            Self::Panic(what) => format!("**Panic:** {what}"),
            Self::Crash(how) => format!("**Crash:** {how}"),
            Self::Frozen => "**Frozen:** the app did not answer or quit in 30 s".into(),
            Self::Unexpected(what) => format!("**Unexpected:** {what}"),
        }
    }
}

/// Reads from the end of the app whether something went wrong.
pub(super) fn judge(ending: &Ending) -> Vec<Finding> {
    let mut found = panics(&ending.log);
    if ending.lost == Some(Lost::Silent) {
        found.push(Finding::Frozen);
    }
    if let Some(status) = ending.status {
        // The driver ends with 1 if a command was not possible, but only when it is
        // asked to quit.
        let is_fine = match status.code() {
            Some(0) => true,
            Some(1) => ending.lost.is_none(),
            _ => false,
        };
        if !is_fine && found.is_empty() {
            found.push(Finding::Crash(status.to_string()));
        }
    }
    found
}

/// The panics in a log. The place is in one line and the message in the next.
fn panics(log: &[String]) -> Vec<Finding> {
    let mut found = Vec::new();
    for (number, line) in log.iter().enumerate() {
        let Some((_, place)) = line.split_once("panicked at ") else {
            continue;
        };
        // The driver looks for elements by trying, and catches these itself.
        if place.contains("test_support") {
            continue;
        }
        let message = log.get(number + 1).map_or("", String::as_str);
        let finding = Finding::Panic(format!("`{}` {message}", place.trim_end_matches(':')));
        if !found.contains(&finding) {
            found.push(finding);
        }
    }
    found
}

/// Everything found so far, and where the results go.
pub(super) struct Findings {
    folder: PathBuf,
    found: Vec<(String, Finding)>,
    rounds: usize,
    /// Errors in the log. They may have good reasons on a computer without a desktop.
    errors: Vec<String>,
}

impl Findings {
    pub(super) fn new(folder: &Path) -> Self {
        Self {
            folder: folder.to_path_buf(),
            found: Vec::new(),
            rounds: 0,
            errors: Vec::new(),
        }
    }

    pub(super) const fn len(&self) -> usize {
        self.found.len()
    }

    pub(super) fn picture(&self, round: &str) -> PathBuf {
        let file = self.folder.join(format!("{round}.png"));
        std::path::absolute(&file).unwrap_or(file)
    }

    /// Takes the findings of one round, and keeps its commands and its log.
    pub(super) fn add(&mut self, round: &str, found: Vec<Finding>, ending: &Ending) -> Result<()> {
        self.rounds += 1;
        for line in &ending.log {
            // Without the time, or none would be the same as another.
            let Some((_, what)) = line.split_once(" ERROR ") else {
                continue;
            };
            // The graphics library reports what it tries at the start, with addresses.
            if !what.starts_with("wgpu_hal") && !self.errors.iter().any(|known| known == what) {
                self.errors.push(what.to_owned());
            }
        }
        let file = |kind: &str| self.folder.join(format!("{round}.{kind}"));
        fs::write(file("commands.txt"), ending.commands.join("\n") + "\n")?;
        fs::write(file("log.txt"), ending.log.join("\n") + "\n")?;
        if !found.is_empty() {
            // The files may not survive: on Windows random keys have reached the program
            // that takes them away.
            println!("  the last commands: {}", last(&ending.commands, 15, "; "));
            println!("  the last words:\n{}", last(&ending.log, 10, "\n"));
        }
        for finding in found {
            println!("  {}", finding.describe());
            self.found.push((round.to_owned(), finding));
        }
        Ok(())
    }

    /// Writes `report.md`, and fails if there is something in it to look at.
    pub(super) fn report(&self, seed: u64) -> Result<()> {
        let text = self.write_up(seed);
        fs::write(self.folder.join("report.md"), &text)?;
        println!("\n{text}");
        if self.found.is_empty() {
            return Ok(());
        }
        bail!("{} finding(s)", self.found.len())
    }

    fn write_up(&self, seed: u64) -> String {
        let system = std::env::consts::OS;
        let mut text = format!(
            "## Bug hunt on {system}\n\n{} round(s) from seed {seed}, {} finding(s)\n",
            self.rounds,
            self.found.len()
        );
        if !self.found.is_empty() {
            text.push_str("\n| Round | Finding |\n| --- | --- |\n");
        }
        for (round, finding) in &self.found {
            let what = finding.describe().replace('|', "\\|");
            // Writing to a string cannot fail.
            let _ = writeln!(text, "| `{round}` | {what} |");
        }
        if !self.errors.is_empty() {
            text.push_str("\nErrors in the log, which need not be bugs:\n\n```text\n");
            for error in &self.errors {
                let _ = writeln!(text, "{error}");
            }
            text.push_str("```\n");
        }
        text
    }
}

/// The end of a list in one text.
fn last(lines: &[String], count: usize, between: &str) -> String {
    lines[lines.len().saturating_sub(count)..].join(between)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn panics_are_found_once_with_their_message() {
        let text = "warn\nthread 'main' (7) panicked at app/a.rs:1:2:\nno | way\nnote: x\n";
        let found = panics(&log(&text.repeat(2)));
        assert_eq!(found, [Finding::Panic("`app/a.rs:1:2` no | way".into())]);
    }

    #[test]
    fn what_the_driver_catches_is_no_finding() {
        let text = "thread 'main' (7) panicked at /x/gpui-base/src/test_support/a.rs:1:2:\nno";
        assert_eq!(panics(&log(text)), []);
    }

    #[test]
    fn an_app_that_is_silent_is_frozen() {
        let mut ending = Ending {
            lost: Some(Lost::Silent),
            status: None,
            log: Vec::new(),
            commands: Vec::new(),
        };
        assert_eq!(judge(&ending), [Finding::Frozen]);
        ending.lost = None;
        assert_eq!(judge(&ending), []);
    }

    #[cfg(unix)]
    #[test]
    fn the_way_it_ended_tells_a_crash() {
        use std::os::unix::process::ExitStatusExt as _;
        let judged = |raw, lost| {
            judge(&Ending {
                lost,
                status: Some(std::process::ExitStatus::from_raw(raw)),
                log: Vec::new(),
                commands: Vec::new(),
            })
            .len()
        };
        // An exit code is in the second byte, a signal in the first.
        assert_eq!(judged(0, Some(Lost::Ended)), 0);
        assert_eq!(judged(1 << 8, None), 0);
        assert_eq!(judged(1 << 8, Some(Lost::Ended)), 1);
        assert_eq!(judged(11, None), 1);
    }

    #[test]
    fn a_report_names_the_round() {
        let mut findings = Findings::new(Path::new("nowhere"));
        findings
            .found
            .push(("seed-3".into(), Finding::Panic("a | b".into())));
        let text = findings.write_up(1);
        assert!(text.contains("| `seed-3` | **Panic:** a \\| b |"), "{text}");
    }
}
