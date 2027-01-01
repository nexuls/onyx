//! Says how long the analysis of a folder takes, to compare it with other programs:
//! `cargo run -p onyx-usage --example weigh -- /usr`

use std::sync::mpsc::channel;
use std::time::Instant;

use onyx_core::AbsPath;
use onyx_usage::{News, Scan, UsageTree};

fn main() {
    let folder = std::env::args_os().nth(1).unwrap_or_else(|| "/usr".into());
    let Ok(folder) = AbsPath::parse(folder) else {
        println!("The path has to begin at the root.");
        return;
    };
    let (tell, heard) = channel();
    let start = Instant::now();
    let _scan = Scan::start(folder, move |news| drop(tell.send(news)));
    for news in heard {
        let News::Done(result) = news else { continue };
        let took = start.elapsed();
        match result {
            Ok(tree) => {
                let root = tree.node(UsageTree::ROOT);
                let (size, items) = (root.size, root.items);
                let (missed, left_out) = (tree.missed(), tree.elsewhere());
                let bytes = size.bytes();
                println!("{size} ({bytes} bytes), {items} items in {took:?}");
                println!("{missed} unreadable, {left_out} on other drives");
            }
            Err(error) => println!("{error}"),
        }
        return;
    }
}
