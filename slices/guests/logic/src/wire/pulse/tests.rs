//! Tests of the numbers, with a line that is made slow on purpose.

use onyx_talk::{Act, Action};

use super::*;

const fn ms(count: u64) -> Duration {
    Duration::from_millis(count)
}

/// Asks for a while. `answer` gives how long each answer takes, or `None` if it is lost.
fn play(pulse: &mut Pulse, start: Instant, answer: impl Fn(u32) -> Option<u64>) -> Instant {
    let mut now = start;
    for _ in 0..MOST {
        now = now.max(pulse.due());
        let number = pulse.ask(now).unwrap();
        if let Some(took) = answer(number) {
            assert!(pulse.answered(number, now + ms(took)));
        }
    }
    now + LATE
}

#[test]
fn a_slow_line_shows_its_numbers() {
    let start = Instant::now();
    let mut pulse = Pulse::new(crate::secret::Side::Host, start);
    pulse.go_direct(start);
    assert_eq!(pulse.quality(start), None, "nothing is made up");
    // 80 and 100 in turn, and each tenth is lost.
    let end = play(&mut pulse, start, |it| {
        (it % 10 != 0).then_some(80 + u64::from(it % 2) * 20)
    });
    let quality = pulse.quality(end).unwrap();
    assert_eq!(quality.loss, Some(Loss { lost: 3, of: 30 }));
    assert!((ms(80)..=ms(100)).contains(&quality.latency));
    assert!((ms(15)..=ms(20)).contains(&quality.jitter), "{quality:?}");
}

#[test]
fn one_slow_answer_moves_nothing() {
    let start = Instant::now();
    let mut pulse = Pulse::new(crate::secret::Side::Host, start);
    let end = play(&mut pulse, start, |it| {
        Some(if it == 30 { 900 } else { 40 })
    });
    let quality = pulse.quality(end).unwrap();
    assert_eq!((quality.latency, quality.loss), (ms(40), None));
}

#[test]
fn silence_shows_as_loss() {
    let start = Instant::now();
    let mut pulse = Pulse::new(crate::secret::Side::Host, start);
    pulse.go_direct(start);
    play(&mut pulse, start, |it| (it == 1).then_some(40));
    assert!(pulse.is_missing());
    let end = pulse.due() + LATE;
    let loss = pulse.quality(end).unwrap().loss.unwrap();
    assert_eq!(loss.percent(), 97);
    // An answer to nothing, and one that came before the way has changed.
    assert!(!pulse.answered(99, end));
    pulse.go_direct(end);
    assert!(!pulse.answered(30, end));
    assert_eq!(pulse.quality(end), None);
}

#[test]
fn an_act_takes_what_we_need_and_the_way() {
    let start = Instant::now();
    let mut pulse = Pulse::new(crate::secret::Side::Host, start);
    play(&mut pulse, start, |_| Some(40));
    let act = |number| {
        FromGuest::Act(Act {
            number,
            seen: 1,
            action: Action::Next,
        })
    };
    let answer = |number, outcome| FromHost::Answer { number, outcome };
    pulse.heard(&act(1), start);
    // Sent again, since the answer took long.
    pulse.heard(&act(1), start + ms(20));
    pulse.tells(&answer(1, Outcome::Done), start + ms(25));
    pulse.heard(&act(1), start + ms(30));
    pulse.tells(&answer(1, Outcome::Done), start + ms(31));
    assert_eq!(pulse.quality(start).unwrap().delay, Some(ms(65)));
    // What was not done says nothing about how long it takes.
    pulse.heard(&act(2), start + ms(100));
    pulse.tells(&answer(2, Outcome::Late), start + ms(101));
    assert_eq!(pulse.quality(start).unwrap().delay, Some(ms(65)));
}

#[test]
fn speed_is_what_really_went() {
    let start = Instant::now();
    let mut pulse = Pulse::new(crate::secret::Side::Host, start);
    pulse.go_direct(start);
    let first = pulse.ask(start).unwrap();
    pulse.answered(first, start + ms(1));
    pulse.sent(4000);
    pulse.got(200);
    pulse.ask(start + DIRECT);
    let quality = pulse.quality(start + DIRECT).unwrap();
    assert_eq!((quality.to_guest, quality.from_guest), (2000, 100));
}
