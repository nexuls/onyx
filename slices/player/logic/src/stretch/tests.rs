//! With tones, whose pitch can be counted.

use std::f64::consts::TAU;

use super::*;

/// A tone of 220 Hz.
#[expect(clippy::cast_possible_truncation, reason = "samples have 32 bits")]
fn tone(count: usize) -> Vec<Frame> {
    let sample = |at| ((frames(at) * 220.0 * TAU / RATE).sin() * 0.5) as f32;
    (0..count).map(|at| [sample(at); 2]).collect()
}

fn heard(stretch: &mut Stretch, speed: f64) -> (Vec<Frame>, Vec<f64>) {
    let (mut all, mut places, mut piece) = (Vec::new(), Vec::new(), Vec::new());
    while let Some(place) = stretch.next(speed, &mut piece) {
        all.extend_from_slice(&piece);
        places.push(place);
    }
    (all, places)
}

/// How often it swings in a second.
fn pitch(sound: &[Frame]) -> f64 {
    let ups = sound
        .windows(2)
        .filter(|pair| pair[0][0] < 0.0 && pair[1][0] >= 0.0);
    frames(ups.count()) * RATE / frames(sound.len())
}

#[test]
fn at_normal_speed_nothing_changes() {
    let sound = tone(48_000);
    let mut stretch = Stretch::new(7.0);
    stretch.push(&sound);
    stretch.finish();
    let (all, places) = heard(&mut stretch, 1.0);
    let same = |(a, b): (&Frame, &Frame)| (a[0] - b[0]).abs() < 1e-6;
    assert!(all.len() >= sound.len() && all.iter().zip(&sound).all(same));
    assert!((places[10] - 7.0 - frames(10 * HOP) / RATE).abs() < 1e-9);
}

#[test]
fn other_speeds_keep_the_pitch() {
    for speed in [0.25, 0.5, 0.75, 1.5, 2.0] {
        let mut stretch = Stretch::new(0.0);
        stretch.push(&tone(96_000));
        stretch.finish();
        let (all, places) = heard(&mut stretch, speed);
        let length = frames(all.len()) / RATE;
        assert!((length * speed - 2.0).abs() < 0.06, "{speed}: {length}");
        assert!(
            (pitch(&all) - 220.0).abs() < 4.0,
            "{speed}: {}",
            pitch(&all)
        );
        // The place that it tells is never far from where it should be.
        for (at, place) in places.iter().enumerate() {
            let ideal = frames(at * HOP) / RATE * speed;
            assert!(
                (place - ideal).abs() < 0.035,
                "{speed}: {place} for {ideal}"
            );
        }
        // No clicks: between two frames there is never more than the tone itself has.
        let jump = all.windows(2).map(|pair| (pair[0][0] - pair[1][0]).abs());
        let worst = jump.take(all.len() - 4 * HOP).fold(0.0, f32::max);
        assert!(worst < 0.03, "{speed}: {worst}");
    }
}

#[test]
fn it_waits_for_more_and_can_leave_something_out() {
    let sound = tone(48_000);
    let mut stretch = Stretch::new(0.0);
    let mut piece = Vec::new();
    assert!(stretch.is_hungry() && stretch.next(1.0, &mut piece).is_none());
    stretch.push(&sound[..4096]);
    assert_eq!(stretch.next(1.0, &mut piece), Some(0.0));
    // More than is there yet.
    stretch.skip_to(0.5);
    stretch.push(&sound[4096..]);
    stretch.finish();
    let place = stretch.next(1.0, &mut piece).unwrap();
    assert!((place - 0.5).abs() < 1e-6);
    assert_eq!(piece[0], sound[24_000]);
    stretch.skip_to(0.1);
    assert!(stretch.place() > 0.5);
    heard(&mut stretch, 1.0);
    assert!(stretch.is_over());
}
