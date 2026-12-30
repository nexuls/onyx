//! Tests of a talk with guests, whose network is only pretended: what they do reaches the
//! audience, and what the audience sees reaches them.

use std::time::Duration;

use onyx_guests::talk::{Place, Thickness, Tint, Touch, Written};
use onyx_guests_ui::Sharing;
use onyx_guests_ui::testing::{knock, measure, next, set_silent_meeting_point, signal, touch};
use onyx_settings::General;
use onyx_ui::change_settings;

use super::git::{click, wait_for_label};
use super::talks::begin;
use super::transfers::press;
use super::*;

fn guests(cx: &mut TestAppContext) -> Entity<Sharing> {
    cx.update(|cx| crate::sharing::guests(cx)).unwrap()
}

/// Guests change nothing before the audience sees the slide. No window is drawn by itself
/// here, so that takes until the talk no longer waits for one. When that begins depends on
/// the picture of the slide.
#[track_caller]
fn wait_until_seen(cx: &mut TestAppContext) {
    let start = Instant::now();
    while !cx.update(|cx| crate::sharing::is_seen(cx)) {
        assert!(start.elapsed() < Duration::from_secs(20), "never seen");
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[gpui_kit::test]
async fn a_guest_with_control_changes_the_slide_for_the_audience(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let _silence = cx.update(set_silent_meeting_point);
    let (window, _shell) = begin(&tree, cx).await;
    click(window, "Remote control", cx);
    wait_for_label(window, "The link as a QR code", cx);
    wait_until_seen(cx);
    let sharing = guests(cx);
    cx.update(|cx| knock(&sharing, 1, "Mira", cx));
    click(window, "Admit Mira", cx);
    click(window, "Give control to Mira", cx);
    cx.update(|cx| next(&sharing, 1, 1, cx));
    wait_for_label(window, "Presenting 2 / 9", cx);

    // The end of the presentation is the end for all guests.
    let slides = cx.update(|cx| cx.windows().into_iter().find(|it| *it != window));
    press(slides.unwrap(), "escape", cx);
    wait_for_label(window, "Present", cx);
    assert!(!cx.update(|cx| sharing.read(cx).is_shared()));
    assert!(cx.update(|cx| crate::sharing::guests(cx)).is_none());
}

/// What a guest writes is drawn by this computer, where the audience and the speaker see it.
#[gpui_kit::test]
async fn what_a_guest_draws_is_seen_by_the_audience(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let _silence = cx.update(set_silent_meeting_point);
    let (window, _shell) = begin(&tree, cx).await;
    click(window, "Remote control", cx);
    let sharing = guests(cx);
    cx.update(|cx| knock(&sharing, 1, "Mira", cx));
    click(window, "Admit Mira", cx);
    wait_until_seen(cx);
    let write = Touch::Write {
        at: Place(2000, 2000),
        words: Written::parse("Look here"),
        tint: Tint::Blue,
        thickness: Thickness::Medium,
        length: 9000,
        instead: None,
    };
    let audience = cx.update(|cx| cx.windows().into_iter().find(|it| *it != window));
    let audience = audience.unwrap();
    let is_seen = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.update_window(audience, |_, window, cx| {
            window.draw(cx).clear(cx);
            !window.find_all_by_label("Look here").is_empty()
        })
        .unwrap()
    };
    // Whoever has no control draws nothing.
    cx.update(|cx| touch(&sharing, 1, 1, vec![write.clone()], cx));
    assert!(!is_seen(cx));
    click(window, "Give control to Mira", cx);
    cx.update(|cx| touch(&sharing, 1, 1, vec![Touch::Lift, write], cx));
    assert!(is_seen(cx));
    // The numbers go on where the last ones ended.
    let undo = vec![Touch::Lift, Touch::Lift, Touch::Undo];
    cx.update(|cx| touch(&sharing, 1, 1, undo, cx));
    assert!(!is_seen(cx));
}

/// What a guest tells is for the speaker. The audience sees nothing but the slides.
#[gpui_kit::test]
async fn the_audience_never_sees_a_signal(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let _silence = cx.update(set_silent_meeting_point);
    let (window, _shell) = begin(&tree, cx).await;
    click(window, "Remote control", cx);
    let sharing = guests(cx);
    cx.update(|cx| knock(&sharing, 1, "Mira", cx));
    click(window, "Admit Mira", cx);
    cx.update(|cx| signal(&sharing, 1, "5 minutes left", cx));
    wait_for_label(window, "Mira: 5 minutes left", cx);
    let audience = cx.update(|cx| cx.windows().into_iter().find(|it| *it != window));
    let is_seen = cx.update_window(audience.unwrap(), |_, window, cx| {
        window.draw(cx).clear(cx);
        window.try_find_by_label("Mira: 5 minutes left").is_some()
    });
    assert!(!is_seen.unwrap());
}

/// Letters and digits are commands of the talk, except in the field.
#[gpui_kit::test]
async fn a_name_is_typed_without_touching_the_talk(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let _silence = cx.update(set_silent_meeting_point);
    let (window, _shell) = begin(&tree, cx).await;
    click(window, "Remote control", cx);
    click(window, "Change your name", cx);
    cx.simulate_input(window, "nb 7");
    press(window, "enter", cx);
    wait_for_label(window, "nb 7 (you): Has control", cx);
    wait_for_label(window, "Presenting 1 / 9", cx);
    // The keys belong to the talk again.
    press(window, "right", cx);
    wait_for_label(window, "Presenting 2 / 9", cx);
}

#[gpui_kit::test]
async fn nothing_is_shared_by_itself(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let _silence = cx.update(set_silent_meeting_point);
    let (window, _shell) = begin(&tree, cx).await;
    press(window, "right", cx);
    let sharing = guests(cx);
    assert!(!cx.update(|cx| sharing.read(cx).is_shared()));
}

/// The bar of the pane tells about the connections while the speaker view is in front.
#[gpui_kit::test]
async fn the_status_bar_tells_how_good_the_connection_is(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let _silence = cx.update(set_silent_meeting_point);
    let (window, _shell) = begin(&tree, cx).await;
    click(window, "Remote control", cx);
    let sharing = guests(cx);
    cx.update(|cx| knock(&sharing, 1, "Mira", cx));
    click(window, "Admit Mira", cx);
    cx.update(|cx| measure(&sharing, 1, 42, cx));
    let words = "Mira: good connection, 42 ms, direct";
    // It goes from the notes to all numbers, and back.
    click(window, "Notes", cx);
    click(window, words, cx);
    wait_for_label(window, "Mira: good connection, direct", cx);
    click(window, words, cx);
    wait_for_label(window, "You have control", cx);

    // Without the bar, the button above has the same.
    cx.update(|cx| change_settings::<General>(cx, |it| it.status_bars = false));
    wait_for_label(window, "1 guest, good connection", cx);
    cx.update(|cx| change_settings::<General>(cx, |it| it.status_bars = true));
    wait_for_label(window, words, cx);
    let slides = cx.update(|cx| cx.windows().into_iter().find(|it| *it != window));
    press(slides.unwrap(), "escape", cx);
    wait_for_label(window, "Present", cx);
    let is_there = cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        window.try_find_by_label(words).is_some()
    });
    assert!(!is_there.unwrap());
}
