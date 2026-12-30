//! `cargo xtask hunt`: uses the real app to find what goes wrong while it runs.
//!
//! First come the tours, which do what users do and look at the disk afterwards.
//! Then random keys, clicks and drags, round after round, each with a home folder of
//! its own. A crash, a panic, an app that no longer answers and a tour with another end
//! than expected are findings, and each comes with the commands that led to it.

#![allow(
    clippy::disallowed_methods,
    reason = "it writes only its results and into homes that it made"
)]

mod app;
mod findings;
mod home;
mod menus;
mod monkey;
mod mouse;
mod random;
mod tour;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail, ensure};

use app::{App, Lost};
use findings::{Finding, Findings};
use home::Home;

/// Random keys can reach every file of the user, so this has to be said out loud.
const CONSENT: &str = "ONYX_HUNT_MAY_HARM";

/// More rounds that end badly tell nothing new.
const ENOUGH: usize = 20;

const USAGE: &str = "usage: cargo xtask hunt <program> <folder for results> [--seed <number>] [--minutes <number>] [--tour <name>|none]";

/// What to do, from the command line.
#[derive(Debug, PartialEq, Eq)]
struct Plan {
    program: PathBuf,
    results: PathBuf,
    seed: u64,
    time: Duration,
    /// Only the tour with this name, to try it alone. "none" leaves out all of them.
    tour: Option<String>,
}

impl Plan {
    fn parse(args: &[&str]) -> Result<Self> {
        let [program, results, options @ ..] = args else {
            bail!(USAGE);
        };
        let mut plan = Self {
            program: program.into(),
            results: results.into(),
            seed: 1,
            time: Duration::from_mins(1),
            tour: None,
        };
        for option in options.chunks(2) {
            match option {
                ["--seed", seed] => plan.seed = seed.parse().context("the seed is a number")?,
                ["--minutes", minutes] => {
                    let minutes: u32 = minutes.parse().context("minutes are a number")?;
                    plan.time = Duration::from_mins(minutes.into());
                }
                ["--tour", name] => plan.tour = Some((*name).to_owned()),
                _ => bail!(USAGE),
            }
        }
        Ok(plan)
    }
}

/// Runs everything, writes the results, and fails if something was found.
pub(crate) fn run(args: &[&str]) -> Result<()> {
    let plan = Plan::parse(args)?;
    ensure!(
        std::env::var_os(CONSENT).is_some_and(|it| it == "yes"),
        "the hunt presses random keys, which can delete real files and run commands.\n\
         Run it where nothing can be lost, see .agents/guides/testing.md, with {CONSENT}=yes"
    );
    let program = std::path::absolute(&plan.program)?;
    ensure!(program.is_file(), "{} is no program", program.display());
    std::fs::create_dir_all(&plan.results)?;

    let mut findings = Findings::new(&plan.results);
    let is_wanted = |name| plan.tour.as_deref().is_none_or(|only| only == name);
    for tour in tour::all()?.iter().filter(|tour| is_wanted(tour.name)) {
        println!("tour: {}", tour.name);
        round(&program, tour.name, &mut findings, |app, home| {
            tour.walk(app, home)
        })?;
    }

    if mouse::IS_NEEDED && is_wanted(mouse::NAME) {
        println!("tour: {}", mouse::NAME);
        round(&program, mouse::NAME, &mut findings, |app, _| {
            mouse::walk(app)
        })?;
    }

    let begun = Instant::now();
    let mut seed = plan.seed;
    while begun.elapsed() < plan.time && findings.len() < ENOUGH {
        let name = format!("seed-{seed}");
        println!("random: {name}");
        round(&program, &name, &mut findings, |app, _| {
            monkey::play(app, seed)
        })?;
        seed = seed.wrapping_add(1);
    }
    findings.report(plan.seed)
}

/// Starts the app in a fresh home, lets somebody use it, and judges how it ended.
fn round(
    program: &Path,
    name: &str,
    findings: &mut Findings,
    play: impl FnOnce(&mut App, &Home) -> Result<(), Trouble>,
) -> Result<()> {
    let home = Home::new()?;
    let mut app = App::start(program, &home)?;
    let played = play(&mut app, &home);
    if played.is_err() {
        app.take_picture(&findings.picture(name));
    }
    let (lost, wrong) = match played {
        Ok(()) => (None, None),
        Err(Trouble::Lost(lost)) => (Some(lost), None),
        Err(Trouble::Wrong(finding)) => (None, Some(finding)),
    };
    let ending = app.finish(lost);
    let mut found = findings::judge(&ending);
    found.extend(wrong);
    findings.add(name, found, &ending)
}

/// Why nobody could go on using the app.
enum Trouble {
    /// It is gone, or does not answer.
    Lost(Lost),
    /// It did something else than it should.
    Wrong(Finding),
}

impl From<Lost> for Trouble {
    fn from(lost: Lost) -> Self {
        Self::Lost(lost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_read() {
        let plan = Plan::parse(&["onyx", "out", "--minutes", "5", "--seed", "42"]).unwrap();
        assert_eq!((plan.seed, plan.time), (42, Duration::from_mins(5)));
        assert_eq!(Plan::parse(&["onyx", "out"]).unwrap().seed, 1);
    }

    #[test]
    fn anything_else_is_refused() {
        for args in [
            &["onyx"][..],
            &["onyx", "out", "--seed"],
            &["onyx", "out", "--seed", "x"],
            &["onyx", "out", "--sed", "1"],
        ] {
            assert!(Plan::parse(args).is_err(), "{args:?}");
        }
    }
}
