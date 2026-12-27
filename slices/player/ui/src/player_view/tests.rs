//! Tests with a simulated hand and films that are made up. The film runs in real time, so
//! they wait a little where something has to come from the decoder.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, ScrollDelta,
    ScrollEvent, TestAppContext, VisualTestContext, WindowOptions, point, px,
};
use onyx_player::{State, Volume};
use onyx_testkit::Tree;

use super::*;
use crate::actions;

mod keys;
mod left;
mod walking;
mod words;

const FILM: &str = "seconds 100\npicture 64 36\nsound\nsound\nchapter 0 Sea\nchapter 40 Land";

struct Cinema {
    hand: VisualTestContext,
    view: Entity<PlayerView>,
    tree: Tree,
}

async fn open(text: &str, start: Start, cx: &mut TestAppContext) -> Cinema {
    let tree = Tree::new(&[]);
    tree.write("film.mp4", text);
    open_in(tree, start, cx).await
}

async fn open_in(tree: Tree, start: Start, cx: &mut TestAppContext) -> Cinema {
    onyx_player::testing::make_up();
    cx.executor().allow_parking();
    let path = AbsPath::parse(tree.at("film.mp4")).unwrap();
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        actions::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            let view = cx.new(|cx| PlayerView::new(path, start, cx));
            view.update(cx, |view, cx| view.focus(window, cx));
            view
        })
    });
    let (window, view) = opening.await.unwrap();
    let hand = VisualTestContext::from_window(window, cx);
    let mut cinema = Cinema { hand, view, tree };
    cinema.wait(|view| view.is_settled() || view.problem().is_some());
    cinema
}

impl Cinema {
    fn draw(&mut self) {
        self.hand.update(|window, cx| window.draw(cx).clear(cx));
    }

    /// Lets the film go on until something is true.
    #[track_caller]
    fn wait(&mut self, is_there: impl Fn(&PlayerView) -> bool) {
        for _ in 0..1000 {
            self.hand.run_until_parked();
            if self.view.read_with(&self.hand, |view, _| is_there(view)) {
                return;
            }
            self.draw();
            std::thread::sleep(Duration::from_millis(5));
            let clock = self.hand.executor().clone();
            clock.advance_clock(Duration::from_millis(5));
        }
        panic!("it never came");
    }

    fn ask<T>(&self, ask: impl Fn(&Player<Arc<RenderImage>>) -> T) -> T {
        self.view
            .read_with(&self.hand, |view, _| ask(view.player().unwrap()))
    }

    fn seconds(&self) -> f64 {
        self.ask(|player| player.place().as_secs_f64())
    }

    /// Whether it is there, or a little later since it goes on.
    fn is_near(&self, seconds: f64) -> bool {
        (seconds - 0.1..seconds + 1.0).contains(&self.seconds())
    }

    fn press(&mut self, key: &str) {
        self.hand.simulate_keystrokes(key);
    }

    fn bounds_of(&mut self, name: &str) -> Bounds<Pixels> {
        self.draw();
        self.hand
            .update(|window, _| window.find_by_label(name).bounds())
    }

    fn middle(&mut self) -> Point<Pixels> {
        self.hand
            .update(|window, _| Bounds::new(Point::default(), window.viewport_size()).center())
    }

    fn click(&mut self, at: Point<Pixels>, click_count: usize) {
        self.draw();
        self.hand.simulate_event(MouseDownEvent {
            position: at,
            button: MouseButton::Left,
            click_count,
            ..MouseDownEvent::default()
        });
        self.hand.simulate_event(MouseUpEvent {
            position: at,
            button: MouseButton::Left,
            click_count,
            ..MouseUpEvent::default()
        });
    }

    fn is_state(&self, state: State) -> bool {
        self.ask(Player::state) == state
    }
}

fn is_playing(view: &PlayerView) -> bool {
    view.player()
        .is_some_and(|player| player.state() == State::Playing)
}

#[gpui_kit::test]
async fn an_opened_film_plays_and_others_wait_to_be_asked(cx: &mut TestAppContext) {
    let mut opened = open(FILM, Start::AtOnce, cx).await;
    opened.wait(is_playing);
    opened.wait(|view| view.player().unwrap().place() > Duration::from_millis(100));

    let mut looked_at = open(FILM, Start::WhenAsked, cx).await;
    assert!(looked_at.is_state(State::Paused));
    assert!(looked_at.ask(|player| player.picture().is_some()));
    looked_at.press("k");
    looked_at.wait(is_playing);
    // Two films at the same time would only be noise.
    assert!(opened.is_state(State::Paused));
}

#[gpui_kit::test]
async fn a_click_plays_and_two_fill_the_screen(cx: &mut TestAppContext) {
    let mut film = open(FILM, Start::WhenAsked, cx).await;
    let mut events = cx.events::<PlayerEvent, _>(&film.view);
    let mut wanted = move || events.try_recv().ok();
    let middle = film.middle();
    film.click(middle, 1);
    film.wait(is_playing);
    film.click(middle, 2);
    assert_eq!(wanted(), Some(PlayerEvent::ExtentWanted(Extent::Full)));

    film.press("t");
    assert_eq!(wanted(), Some(PlayerEvent::ExtentWanted(Extent::Theatre)));
    // Inside there is nothing to leave.
    film.press("escape");
    assert_eq!(wanted(), None);
    let view = film.view.clone();
    view.update(&mut film.hand, |view, cx| view.set_extent(Extent::Full, cx));
    film.press("f");
    assert_eq!(wanted(), Some(PlayerEvent::ExtentWanted(Extent::Inside)));
    film.press("escape");
    assert_eq!(wanted(), Some(PlayerEvent::ExtentWanted(Extent::Inside)));
}

#[gpui_kit::test]
async fn the_bar_is_dragged_and_the_wheel_turns_the_volume(cx: &mut TestAppContext) {
    let mut film = open(FILM, Start::WhenAsked, cx).await;
    let bar = film.bounds_of("Place in the film");
    let at = |part: f32| point(bar.left() + bar.size.width * part, bar.center().y);
    let none = Modifiers::default();
    film.hand
        .simulate_mouse_down(at(0.5), MouseButton::Left, none);
    assert!(film.is_near(50.0));
    film.draw();
    // Also far above the bar.
    let above = at(0.25) - point(px(0.0), px(200.0));
    film.hand
        .simulate_mouse_move(above, MouseButton::Left, none);
    assert!(film.is_near(25.0));
    film.draw();
    film.hand.simulate_mouse_up(above, MouseButton::Left, none);
    film.draw();
    film.hand.simulate_mouse_move(at(0.9), None, none);
    assert!(film.is_near(25.0));
    // It was no click on the film.
    assert!(film.is_state(State::Paused));

    let position = film.bounds_of("Sound off").center();
    film.hand.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Lines(point(0.0, -1.0)),
        ..ScrollEvent::default()
    });
    let volume = film.ask(|player| player.look().volume.hundredths());
    assert!(volume < Volume::default().hundredths());
}

#[gpui_kit::test]
async fn films_of_every_shape_fit_into_the_room(cx: &mut TestAppContext) {
    for text in ["seconds 9\npicture 36 640", "seconds 9\npicture 640 36"] {
        let film = open(text, Start::WhenAsked, cx).await;
        film.view.read_with(&film.hand, |view, _| {
            let (room, place) = (view.room.size, view.place_of_picture());
            let beside = place.origin * 2.0;
            assert!(place.size.width <= room.width && place.size.height <= room.height);
            assert!(beside.x == px(0.0) || beside.y == px(0.0));
            let widths = place.size.width + beside.x - room.width;
            let heights = place.size.height + beside.y - room.height;
            assert!(widths.abs() < px(0.01) && heights.abs() < px(0.01));
        });
    }
}

#[gpui_kit::test]
async fn buttons_leave_while_a_film_plays(cx: &mut TestAppContext) {
    let mut film = open(FILM, Start::AtOnce, cx).await;
    film.wait(is_playing);
    let middle = film.middle();
    let none = Modifiers::default();
    film.hand.simulate_mouse_move(middle, None, none);
    film.wait(PlayerView::has_controls);
    film.hand.executor().advance_clock(Duration::from_secs(4));
    film.wait(|view| !view.has_controls());
    film.press("k");
    film.wait(PlayerView::has_controls);
}

#[gpui_kit::test]
async fn what_cannot_be_played_says_why(cx: &mut TestAppContext) {
    let nothing = open("hello", Start::AtOnce, cx).await;
    let problem = |film: &Cinema| film.view.read_with(&film.hand, |view, _| view.problem());
    assert!(problem(&nothing).unwrap().contains("nothing to play"));
    // Keys do no harm there.
    let mut nothing = nothing;
    nothing.press("k l 5 > m . t");

    let song = open("seconds 9\nsound\ntitle Waves", Start::WhenAsked, cx).await;
    assert_eq!(problem(&song), None);
    let title = song.view.read_with(&song.hand, |view, _| view.title());
    assert_eq!(title, "Waves");
    drop(song.tree);
}
