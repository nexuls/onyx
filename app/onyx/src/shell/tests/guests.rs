//! Tests of a talk with guests, whose network is only pretended: what they do reaches the
//! audience, and what the audience sees reaches them.

use std::time::Duration;

use onyx_guests_ui::Sharing;
use onyx_guests_ui::testing::{knock, next, set_silent_meeting_point};

use super::git::{click, wait_for_label};
use super::talks::begin;
use super::transfers::press;
use super::*;

fn guests(cx: &mut TestAppContext) -> Entity<Sharing> {
    cx.update(|cx| crate::sharing::guests(cx)).unwrap()
}

#[gpui_kit::test]
async fn a_guest_with_control_changes_the_slide_for_the_audience(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let _silence = cx.update(set_silent_meeting_point);
    let (window, _shell) = begin(&tree, cx).await;
    click(window, "Remote control", cx);
    wait_for_label(window, "The link as a QR code", cx);
    // No window is drawn by itself here, so the talk waits until it counts as seen.
    cx.executor().advance_clock(Duration::from_secs(3));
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
