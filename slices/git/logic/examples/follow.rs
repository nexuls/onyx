//! Shows what the feed sees of a repository, until the program is stopped:
//! `cargo run -p onyx-git --example follow -- <folder>`

use std::sync::mpsc::channel;
use std::time::Instant;

use onyx_core::AbsPath;
use onyx_git::{Feed, Git, Repository};
use onyx_jobs::Control;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args_os().nth(1).ok_or("which folder?")?;
    let folder = AbsPath::parse(std::path::absolute(folder)?)?;
    let git = Git::find().ok_or("git is not installed")?;
    let start = Instant::now();
    let found = Repository::around(&folder, &git, &Control::default())?;
    let repository = found.ok_or("there is no repository")?;
    println!(
        "{:?}: {}",
        start.elapsed(),
        repository.root().as_path().display()
    );
    let (sender, news) = channel();
    let _feed = Feed::open(repository, move |snapshot| _ = sender.send(snapshot));
    for snapshot in news {
        let time = start.elapsed();
        match snapshot.state {
            Ok(state) => println!(
                "{time:?}: {} changes, live: {}, {:?}, {:?}",
                state.status.changes.len(),
                snapshot.live,
                state.status.head,
                state.unfinished
            ),
            Err(error) => println!("{time:?}: {error}"),
        }
    }
    Ok(())
}
