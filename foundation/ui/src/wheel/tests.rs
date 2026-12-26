//! The movement alone, and a wheel that is turned over something in a window.

use std::time::Duration;

use gpui_kit::{Modifiers, ScrollHandle, TestAppContext, VisualTestContext, div, px};

use super::*;

const FRAME: Duration = Duration::from_millis(10);

#[test]
fn a_notch_gathers_speed_and_goes_the_whole_way() {
    let mut track = Track::default();
    track.add(-3.0);
    let steps: Vec<_> = std::iter::repeat_with(|| track.advance(FRAME.as_secs_f32()))
        .take(60)
        .collect();
    assert!((steps.iter().sum::<f32>() + 3.0).abs() < 1e-4, "{steps:?}");
    // Never back, never more than a line at once, and faster at first.
    assert!(steps.iter().all(|step| (-1.0..=0.0).contains(step)));
    assert!(steps[1] < steps[0], "{steps:?}");
    assert!(steps[..20].iter().sum::<f32>() < -2.8, "{steps:?}");
    assert!(steps[40..].iter().all(|step| *step == 0.0), "{steps:?}");
}

#[test]
fn more_notches_add_up_and_one_back_turns_at_once() {
    let mut track = Track::default();
    track.add(3.0);
    let before = track.advance(0.05);
    let speed = track.speed;
    track.add(3.0);
    assert!((track.speed - speed).abs() < f32::EPSILON, "no jerk");
    assert!((before + track.advance(10.0) - 6.0).abs() < 1e-4);

    track.add(3.0);
    track.advance(0.05);
    track.add(-1.0);
    assert!((track.advance(10.0) + 1.0).abs() < 1e-4);
}

struct Page(ScrollHandle);

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div().id("page").size_full().overflow_y_scroll();
        div()
            .size_full()
            .child(smooth_wheel(window, cx))
            .child(page.track_scroll(&self.0).child(div().h(px(9000.0))))
    }
}

fn page(cx: &mut TestAppContext) -> (ScrollHandle, &mut VisualTestContext) {
    let handle = ScrollHandle::new();
    let page = Page(handle.clone());
    let (_, cx) = cx.add_window_view(|_, _| page);
    cx.run_until_parked();
    (handle, cx)
}

fn turn(delta: ScrollDelta, modifiers: Modifiers, cx: &mut VisualTestContext) {
    cx.simulate_event(ScrollEvent {
        position: point(px(50.0), px(50.0)),
        delta,
        modifiers,
        ..ScrollEvent::default()
    });
}

fn frame(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(FRAME);
    cx.update(Window::simulate_next_frame);
    cx.run_until_parked();
}

const NOTCH: ScrollDelta = ScrollDelta::Lines(Point { x: 0.0, y: -3.0 });

#[gpui_kit::test]
fn a_notch_moves_the_page_over_several_frames(cx: &mut TestAppContext) {
    let (handle, cx) = page(cx);
    turn(NOTCH, Modifiers::default(), cx);
    assert_eq!(handle.offset().y, px(0.0), "not at once");
    let mut places = vec![px(0.0)];
    for _ in 0..60 {
        frame(cx);
        places.push(handle.offset().y);
    }
    assert!(places.is_sorted_by(|above, below| below <= above));
    places.dedup();
    assert!(places.len() > 10, "{places:?}");
    let whole = cx.update(|window, _| window.line_height()) * -3.0;
    let missing = *places.last().unwrap() - whole;
    assert!(missing.abs() < px(0.1), "{places:?}, not {whole:?}");
}

#[gpui_kit::test]
fn a_touchpad_and_less_motion_scroll_at_once(cx: &mut TestAppContext) {
    let (handle, cx) = page(cx);
    let pixels = ScrollDelta::Pixels(point(px(0.0), px(-10.0)));
    turn(pixels, Modifiers::default(), cx);
    assert_eq!(handle.offset().y, px(-10.0));
    cx.update(|_, cx| cx.set_reduce_motion(true));
    turn(NOTCH, Modifiers::default(), cx);
    assert!(handle.offset().y < px(-30.0));
}

#[gpui_kit::test]
fn a_fast_swipe_goes_further_than_the_fingers(cx: &mut TestAppContext) {
    let (handle, cx) = page(cx);
    let step = ScrollDelta::Pixels(point(px(0.0), px(-60.0)));
    for _ in 0..10 {
        turn(step, Modifiers::default(), cx);
        cx.executor().advance_clock(FRAME);
    }
    cx.run_until_parked();
    let way = -handle.offset().y;
    let fingers = px(600.0);
    if cfg!(target_os = "linux") {
        assert!(way > fingers * 1.5 && way < fingers * 3.0, "{way:?}");
    } else {
        assert_eq!(way, fingers);
    }
}

/// Ten steps of fast fingers, and how far the page is then.
fn swipe(handle: &ScrollHandle, cx: &mut VisualTestContext) -> gpui_kit::Pixels {
    let step = ScrollDelta::Pixels(point(px(0.0), px(-15.0)));
    for _ in 0..10 {
        turn(step, Modifiers::default(), cx);
        frame(cx);
    }
    handle.offset().y
}

#[cfg(target_os = "linux")]
#[gpui_kit::test]
fn the_page_runs_out_after_a_swipe(cx: &mut TestAppContext) {
    let (handle, cx) = page(cx);
    let mut places = vec![swipe(&handle, cx)];
    for _ in 0..200 {
        frame(cx);
        places.push(handle.offset().y);
    }
    let steps: Vec<_> = places.windows(2).map(|two| two[0] - two[1]).collect();
    // The first frame may still wait for the fingers, and the next makes up for it.
    assert!(steps[2] > px(10.0), "{steps:?}");
    assert!(
        steps[2..].is_sorted_by(|now, later| now >= later),
        "{steps:?}"
    );
    assert_eq!(steps[199], px(0.0), "it stops");
}

#[gpui_kit::test]
fn without_motion_nothing_runs_out(cx: &mut TestAppContext) {
    let (handle, cx) = page(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let end = swipe(&handle, cx);
    for _ in 0..20 {
        frame(cx);
    }
    assert_eq!(handle.offset().y, end);
}

#[gpui_kit::test]
fn a_click_and_a_key_stop_it(cx: &mut TestAppContext) {
    let (handle, cx) = page(cx);
    for stop in [
        |cx: &mut VisualTestContext| {
            cx.simulate_click(point(px(50.0), px(50.0)), Modifiers::default());
        },
        |cx: &mut VisualTestContext| cx.simulate_keystrokes("a"),
    ] {
        turn(NOTCH, Modifiers::default(), cx);
        frame(cx);
        frame(cx);
        stop(cx);
        let place = handle.offset().y;
        frame(cx);
        frame(cx);
        assert_eq!(handle.offset().y, place);
    }
}

#[gpui_kit::test]
fn the_pointer_stays_where_it_was_moved_meanwhile(cx: &mut TestAppContext) {
    let (handle, cx) = page(cx);
    turn(NOTCH, Modifiers::default(), cx);
    let elsewhere = point(px(300.0), px(200.0));
    cx.simulate_mouse_move(elsewhere, None, Modifiers::default());
    frame(cx);
    frame(cx);
    assert!(handle.offset().y < px(0.0));
    assert_eq!(cx.update(|window, _| window.mouse_position()), elsewhere);
}
