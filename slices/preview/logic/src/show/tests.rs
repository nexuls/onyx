//! Tests of a talk with seven slides.

use std::time::{Duration, Instant};

use super::*;

fn show(slide: usize) -> Show {
    Show::new(slide, 7)
}

#[test]
fn it_stays_between_the_first_and_the_last_slide() {
    let mut show = show(5);
    for (way, slide) in [
        (Move::On, 6),
        (Move::On, 6),
        (Move::Back, 5),
        (Move::First, 0),
        (Move::Back, 0),
        (Move::Down(3), 1),
        (Move::Last, 6),
        (Move::Up(3), 5),
    ] {
        show.go(way);
        assert_eq!(show.slide(), slide, "{way:?}");
    }
    assert_eq!((show.next(), Show::new(99, 7).next()), (Some(6), None));
    assert_eq!(Show::new(3, 0).slide(), 0);
}

#[test]
fn a_number_leads_to_a_slide() {
    let mut show = show(0);
    show.digit(0);
    assert_eq!(show.typed(), None);
    show.digit(0);
    show.digit(4);
    show.enter();
    assert_eq!((show.slide(), show.typed()), (3, None));
    for _ in 0..40 {
        show.digit(9);
    }
    show.enter();
    assert_eq!(show.slide(), 6);
    // Without a number it goes on, and other ways forget it.
    show.go_to(1);
    show.enter();
    show.digit(1);
    show.go(Move::On);
    show.enter();
    assert_eq!(show.slide(), 4);
}

#[test]
fn an_empty_screen_goes_with_the_next_slide() {
    let mut show = show(2);
    show.toggle_empty(Shade::Black);
    show.toggle_empty(Shade::White);
    assert_eq!(show.scene(), Scene::Empty(Shade::White));
    show.toggle_empty(Shade::White);
    assert_eq!((show.scene(), show.slide()), (Scene::Slide, 2));
    show.toggle_empty(Shade::Black);
    show.go(Move::On);
    assert_eq!((show.scene(), show.slide()), (Scene::Slide, 3));
}

#[test]
fn the_grid_leaves_the_slide_alone_until_one_is_taken() {
    let mut show = show(1);
    show.toggle_grid();
    show.go(Move::Down(3));
    // There is nothing below.
    show.go(Move::Down(3));
    show.go(Move::On);
    assert_eq!(show.scene(), Scene::Grid { chosen: 5 });
    show.go(Move::Up(3));
    show.go(Move::Up(3));
    assert_eq!((show.scene(), show.slide()), (Scene::Grid { chosen: 2 }, 1));
    show.enter();
    assert_eq!((show.scene(), show.slide()), (Scene::Slide, 2));
}

#[test]
fn escape_takes_one_thing_after_the_other() {
    let mut show = show(1);
    show.toggle_grid();
    show.digit(3);
    assert_eq!([show.leave(), show.leave()], [Leaving::GoesOn; 2]);
    assert_eq!(show.leave(), Leaving::Ends);
    show.toggle_empty(Shade::Black);
    assert_eq!(show.leave(), Leaving::Ends);
}

#[test]
fn commands_are_the_way_in() {
    let mut show = show(1);
    for (command, slide, scene) in [
        (TalkCommand::Go(Move::On), 2, Scene::Slide),
        (TalkCommand::ToggleGrid, 2, Scene::Grid { chosen: 2 }),
        (TalkCommand::Digit(5), 2, Scene::Grid { chosen: 2 }),
        (TalkCommand::Enter, 4, Scene::Slide),
        (
            TalkCommand::ToggleEmpty(Shade::White),
            4,
            Scene::Empty(Shade::White),
        ),
        (TalkCommand::GoTo(99), 6, Scene::Slide),
    ] {
        show.obey(command);
        assert_eq!((show.slide(), show.scene()), (slide, scene), "{command:?}");
    }
}

#[test]
fn a_shorter_file_still_has_a_slide() {
    let mut show = show(6);
    show.toggle_grid();
    show.resize(3);
    assert_eq!((show.slide(), show.scene()), (2, Scene::Grid { chosen: 2 }));
}

#[test]
fn the_watch_counts_only_while_it_runs() {
    let start = Instant::now();
    let after = |seconds| start + Duration::from_secs(seconds);
    let mut watch = Stopwatch::start(start);
    assert_eq!(watch.words(after(65)), "1:05");
    watch.toggle(after(65));
    assert_eq!(watch.words(after(500)), "1:05");
    watch.toggle(after(500));
    assert_eq!(watch.words(after(500 + 3600)), "1:01:05");
    watch.reset(after(9000));
    assert_eq!(
        (watch.words(after(9001)).as_str(), watch.is_running()),
        ("0:01", true)
    );
}
