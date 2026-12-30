//! Repository automation: `cargo xtask <command>`.
//!
//! Everything CI runs can be run here first, with the same result. The rules in
//! AGENTS.md that a program can check are checked by this crate, so keeping them
//! does not depend on anyone's memory.

mod check;
mod commits;
mod hunt;
mod release;
mod rules;
mod testing;

use anyhow::{Result, bail};

const HELP: &str = "\
cargo xtask <command>

  check                 run everything CI runs
  check --fast          the same, without the crates that need GPUI
  test                  all tests, also after one fails
  test --excuse-interface
                        the same, but crates with GPUI may fail
  rules                 only the repository rules (a second or less)
  commits <range>       check commit messages, for example main..HEAD
  hunt <program> <dir>  use the real app in every way, to find bugs
  release prepare <patch|minor|major|1.2.3>
                        raise the version and write the changelog
  release notes <1.2.3> print what the changelog says about a version
  release test          give the workspace the number of the next test
  release test-notes    print what changed since the last release";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["check"] => check::run(check::Scope::Everything),
        ["check", "--fast"] => check::run(check::Scope::WithoutUi),
        ["test"] => testing::run(testing::Interface::Counts),
        ["test", "--excuse-interface"] => testing::run(testing::Interface::Excused),
        ["release", "prepare", step] => release::prepare(step),
        ["release", "test"] => release::prepare_test(),
        ["release", "test-notes"] => release::print_test_notes(),
        ["release", "notes", version] => release::print_notes(version),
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
