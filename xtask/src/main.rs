//! Repository automation: `cargo xtask <command>`.
//!
//! Everything CI runs can be run here first, with the same result. The rules in
//! AGENTS.md that a program can check are checked by this crate, so keeping them
//! does not depend on anyone's memory.

mod check;
mod commits;
mod hunt;
mod rules;

use anyhow::{Result, bail};

const HELP: &str = "\
cargo xtask <command>

  check                 run everything CI runs
  check --fast          the same, without the crates that need GPUI
  test logic            all tests of the crates without GPUI, also after one fails
  test interface        the same for the crates with GPUI
  rules                 only the repository rules (a second or less)
  commits <range>       check commit messages, for example main..HEAD
  hunt <program> <dir>  use the real app in every way, to find bugs";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["check"] => check::run(check::Scope::Everything),
        ["check", "--fast"] => check::run(check::Scope::WithoutUi),
        ["test", "logic"] => check::test(check::Part::Logic),
        ["test", "interface"] => check::test(check::Part::Interface),
        ["rules"] => rules::run(&rules::Repo::load()?),
        ["hunt", ref rest @ ..] => hunt::run(rest),
        ["commits", range] => commits::run(range),
        [] | ["help" | "--help" | "-h"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => bail!("unknown command\n\n{HELP}"),
    }
}
