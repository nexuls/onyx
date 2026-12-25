//! Says how long the history of a repository takes to arrive:
//! `cargo run --release -p onyx-git --example history -- <folder> [<file>]`

use std::sync::mpsc::channel;
use std::time::Instant;

use onyx_core::AbsPath;
use onyx_git::{Git, History, HistoryOf, Part, RepoPath, Repository, Search};
use onyx_jobs::Control;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().ok_or("which folder?")?;
    let folder = AbsPath::parse(std::path::absolute(folder)?)?;
    let of = match arguments.next() {
        Some(file) => HistoryOf::File(RepoPath::parse(file)?),
        None => HistoryOf::AllBranches,
    };
    let git = Git::find().ok_or("git is not installed")?;
    let found = Repository::around(&folder, &git, &Control::default())?;
    let repository = found.ok_or("there is no repository")?;

    let since = Instant::now();
    let (sender, parts) = channel();
    let _history = History::start(repository, of, move |part| {
        // Nobody listens after a failure.
        let _ = sender.send(part);
    });
    let mut first = None;
    let mut blocks = Vec::new();
    for part in parts {
        match part {
            Part::Block(place, block) => {
                first.get_or_insert_with(|| since.elapsed());
                blocks.truncate(place);
                blocks.push(block);
            }
            Part::End(result) => {
                result?;
                break;
            }
        }
    }
    let all = since.elapsed();
    let commits: usize = blocks.iter().map(|block| block.commits.len()).sum();
    let width = blocks.iter().map(|block| block.width).max().unwrap_or(0);
    println!("{commits} commits, at most {width} columns");
    println!("the first after {first:?}, all after {all:?}");

    let since = Instant::now();
    let rows: usize = blocks
        .iter()
        .filter_map(|block| block.graph())
        .map(|rows| rows.len())
        .sum();
    println!("{rows} rows of the graph in {:?}", since.elapsed());
    let search = Search::parse("fix ada").ok_or("nothing to look for")?;
    let since = Instant::now();
    let commits = blocks.iter().flat_map(|block| &block.commits);
    let found = commits.filter(|commit| search.finds(commit)).count();
    println!("{found} found in {:?}", since.elapsed());
    Ok(())
}
