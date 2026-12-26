//! Says what git would write about a change, and how long it took to understand it:
//! `cargo run --release -p onyx-git --example diff -- <folder> [<commit>]`

use std::ops::ControlFlow;
use std::time::Instant;

use onyx_core::AbsPath;
use onyx_git::{Columns, CommitId, Content, DiffOf, Git, Repository, Sheet};
use onyx_jobs::Control;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().ok_or("which folder?")?;
    let folder = AbsPath::parse(std::path::absolute(folder)?)?;
    let of = match arguments.next() {
        Some(id) => DiffOf::Commit(CommitId::parse(id)?),
        None => DiffOf::Current,
    };
    let git = Git::find().ok_or("git is not installed")?;
    let control = Control::default();
    let found = Repository::around(&folder, &git, &control)?;
    let repository = found.ok_or("there is no repository")?;

    let mut since = Instant::now();
    let mut lap = || std::mem::replace(&mut since, Instant::now()).elapsed();
    let diff = repository.diff(&of, &control)?;
    let read = lap();
    let sheets: Vec<_> = diff
        .files
        .iter()
        .filter_map(|file| match &file.content {
            Content::Text(patch) => Some((&file.path, Sheet::new(patch))),
            Content::Same
            | Content::Binary
            | Content::Conflict
            | Content::TooLarge
            | Content::Unreadable
            | Content::Submodule { .. } => None,
        })
        .collect();
    let prepared = lap();
    let rows: usize = sheets
        .iter()
        .map(|(_, sheet)| sheet.rows(Columns::Two).len())
        .sum();
    let placed = lap();
    let mut colored = 0;
    for (path, sheet) in &sheets {
        sheet.colors(path, |_| {
            colored += 1;
            ControlFlow::Continue(())
        });
    }
    let colors = lap();

    let counts = diff.counts();
    println!(
        "{} files, {} added, {} removed, {rows} rows, {colored} lines with colours",
        diff.files.len(),
        counts.added,
        counts.removed,
    );
    println!("read {read:?}, prepared {prepared:?}, placed {placed:?}, coloured {colors:?}");
    Ok(())
}
