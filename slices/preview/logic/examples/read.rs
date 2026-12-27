//! Reads files as the app does, and tells what came of it and how long it took.
//!
//! `cargo run -p onyx-preview --example read -- 256 FILE...` for one after another, or
//! with the names in the standard input. Only failures and slow files are listed.

use std::io::{self, BufRead as _};
use std::time::{Duration, Instant};

use onyx_core::AbsPath;
use onyx_preview::{Previews, Side, Urgency};

const SLOW: Duration = Duration::from_millis(300);

fn main() -> io::Result<()> {
    if onyx_preview::is_helper() {
        onyx_preview::serve();
        return Ok(());
    }
    let mut arguments = std::env::args().skip(1);
    let side = arguments
        .next()
        .and_then(|it| it.parse().ok())
        .unwrap_or(256);
    let mut files: Vec<String> = arguments.collect();
    if files.is_empty() {
        files = io::stdin().lock().lines().collect::<Result<_, _>>()?;
    }

    let previews = Previews::start()?;
    let (mut times, before) = (Vec::new(), memory());
    for name in files {
        let Ok(path) = AbsPath::parse(&name) else {
            continue;
        };
        let start = Instant::now();
        let answer = previews.read(path, Side::new(side), Urgency::Visible);
        let answer = answer.recv_blocking().map_err(io::Error::other)?;
        let time = start.elapsed();
        times.push(time);
        match answer {
            Ok(it) if time > SLOW => println!("{time:>8.1?} {:?} {name}", it.original),
            Ok(_) => {}
            Err(error) => println!("{time:>8.1?} {error}: {name}"),
        }
    }
    times.sort();
    let at = |part: usize| {
        times
            .get(times.len() * part / 100)
            .copied()
            .unwrap_or_default()
    };
    println!(
        "{} files, half in {:.1?}, 99 of 100 in {:.1?}",
        times.len(),
        at(50),
        at(99)
    );
    println!("memory of the app: {before} before and {} after", memory());
    Ok(())
}

/// What the system says this process uses.
fn memory() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix("VmRSS:"));
    line.unwrap_or("unknown").trim().to_owned()
}
