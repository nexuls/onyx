//! Tests of what counts as news.

use super::*;

pub(super) fn now(place: u64) -> Now {
    Now {
        piece: Piece {
            path: AbsPath::parse(std::env::temp_dir().join("a song.flac")).unwrap(),
            title: "A song".into(),
            artist: Some("Somebody".into()),
            album: None,
            length: Some(Duration::from_secs(100)),
            picture: None,
        },
        motion: Motion::Playing,
        place: Duration::from_secs(place),
        speed: 2.0,
        volume: 0.5,
        at_end: AtEnd::Stop,
        has_previous: false,
        has_next: true,
    }
}

#[test]
fn only_what_nobody_could_know_is_news() {
    let start = Instant::now();
    let told = |now, seconds| Told {
        now,
        at: start + Duration::from_secs(seconds),
    };
    let first = told(now(10), 0);
    assert_eq!(first.place(first.at), Duration::from_secs(10));
    // Twice as fast, and never further than the end.
    assert_eq!(first.place(told(now(0), 5).at), Duration::from_secs(20));
    assert_eq!(first.place(told(now(0), 90).at), Duration::from_secs(100));

    assert!(!told(now(20), 5).is_news(&first));
    assert!(told(now(15), 5).is_news(&first) && told(now(15), 5).has_jumped(&first));
    let paused = Now {
        motion: Motion::Paused,
        ..now(20)
    };
    let paused = told(paused, 5);
    assert!(paused.is_news(&first) && !paused.has_jumped(&first));
    assert_eq!(paused.place(told(now(0), 50).at), Duration::from_secs(20));
}
