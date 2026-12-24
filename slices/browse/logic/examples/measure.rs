//! Measures how fast a folder is listed, and how soon a change appears.
//!
//! ```sh
//! cargo run --release -p onyx-browse --example measure -- <folder> [<file to change>]
//! ```
//!
//! With a second argument it creates that file in the folder, or adds to it if
//! it exists. Results that inform a decision go to `.agents/state/progress.md`.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use onyx_browse::{Feed, Listing, Options, SortBy};
use onyx_core::AbsPath;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(folder) = args.first().and_then(|folder| AbsPath::parse(folder).ok()) else {
        eprintln!("usage: measure <absolute folder> [<file to change>]");
        return;
    };
    let (sender, snapshots) = channel();
    let start = Instant::now();
    let feed = Feed::open(folder.clone(), Options::default(), move |snapshot| {
        let _ = sender.send((Instant::now(), snapshot));
    });
    let wait = |what: &str, since: Instant| {
        for (at, snapshot) in &snapshots {
            let rows = snapshot.listing.rows().map_or(0, onyx_browse::Rows::count);
            let done = !matches!(snapshot.listing, Listing::Loading(_));
            let state = if done { what } else { "partly listed" };
            println!("{state:>14}: {rows} rows after {:?}", at - since);
            if done {
                return;
            }
        }
    };
    wait("listed", start);

    let since = Instant::now();
    let options = Options {
        order: Options::default().order.after_click(SortBy::Size),
        ..Options::default()
    };
    feed.set_options(options);
    wait("sorted", since);

    if let Some(name) = args.get(1) {
        // The watch may still report what happened before the start.
        std::thread::sleep(Duration::from_millis(200));
        let path = folder.as_path().join(Path::new(name));
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .expect("a file");
        let since = Instant::now();
        file.write_all(b"x").expect("room for one byte");
        wait("change seen", since);
    }
}
