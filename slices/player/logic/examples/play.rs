//! Plays films without a window, and says how each one went. For files that
//! give trouble:
//!
//! ```sh
//! cargo run -p onyx-player --example play -- film.mkv @90 other.mp4
//! ```
//!
//! `@90` lets the films behind it begin at that second, and `aloud` lets them be heard.

use std::sync::Arc;
use std::time::{Duration, Instant};

use onyx_core::AbsPath;
use onyx_player::{Look, Loudness, Make, Output, Player, Size, Speed, State, Volume, decoder};

/// Nobody wants to wait for a whole film.
const LONGEST: Duration = Duration::from_secs(12);

fn main() {
    let (mut from, mut output) = (Duration::ZERO, Output::Nobody);
    for word in std::env::args().skip(1) {
        if let Some(second) = word.strip_prefix('@') {
            from = Duration::from_secs(second.parse().unwrap_or_default());
            continue;
        }
        if word == "aloud" {
            output = Output::Loudspeaker;
            continue;
        }
        println!("{word}: {}", play(&word, from, output));
    }
}

fn play(word: &str, from: Duration, output: Output) -> String {
    let start = Instant::now();
    let path = std::fs::canonicalize(word).ok();
    let Some((path, decoder)) = path.and_then(|it| AbsPath::parse(it).ok()).zip(decoder()) else {
        return "no such file, or no ffmpeg".into();
    };
    let film = match decoder.film(&path) {
        Ok(film) => Arc::new(film),
        Err(error) => return format!("{error} (after {:.1?})", start.elapsed()),
    };
    let size = film
        .vision
        .as_ref()
        .map(|it| it.size.within((640.0, 640.0)));
    let look = Look {
        size: size.or_else(|| Size::new(2, 2)).expect("two is a size"),
        speed: Speed::NORMAL,
        volume: Volume::default(),
        loudness: Loudness::AsMade,
    };
    let make: Make<()> = Arc::new(|_, _| Some(()));
    let duration = film.duration;
    let mut player = Player::new((decoder, path, film), make, look, output, from);
    player.play();
    let mut first = None;
    while start.elapsed() < LONGEST {
        let now = Instant::now();
        player.tick(now);
        match player.state() {
            State::Ended | State::Cut | State::Failed => break,
            State::Playing => first = first.or(Some(start.elapsed())),
            State::Waiting | State::Paused => {}
        }
        std::thread::sleep(player.rest(now).unwrap_or(Duration::from_millis(4)));
    }
    let error = player.error().map(|error| format!(" because {error}"));
    format!(
        "{:?}{} at {:.1?} of {duration:.1?}, began after {first:.1?}, {:?}",
        player.state(),
        error.unwrap_or_default(),
        player.place(),
        player.stats(),
    )
}
