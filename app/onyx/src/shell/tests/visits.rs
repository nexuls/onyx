//! Tests of the talk of somebody else in a tab. The speaker is only pretended.

use std::time::Duration;

use onyx_guests::talk::{Change, Detail, Mark, Place, Tint, Whole};
use onyx_guests_ui::Visiting;
use onyx_guests_ui::testing::pretended::{admit, draw, lose, measure, send_slide, show};
use onyx_guests_ui::testing::{Silence, set_silent_meeting_point};
use onyx_preview::testing::{read_here, slide_picture};
use onyx_workbench::TabContent;

use super::git::{click, wait_for_label};
use super::transfers::press;
use super::*;

pub(super) fn whole(slide: u32, detail: Detail) -> Whole {
    Whole {
        deck: 0,
        slide,
        detail,
        data: slide_picture(u8::try_from(slide).unwrap()),
    }
}

/// The visit in the tab in front.
pub(super) fn visit(shell: &Shell, cx: &App) -> Entity<Visiting> {
    let tab = shell.files.read(cx).current(cx).read(cx);
    tab.visit().unwrap().read(cx).visiting().clone()
}

struct Seat {
    window: AnyWindowHandle,
    shell: Entity<Shell>,
    visiting: Entity<Visiting>,
    _silence: Silence,
}

/// A guest who sees the third of nine slides.
async fn sit(tree: &Tree, has_control: bool, cx: &mut TestAppContext) -> Seat {
    read_here();
    let silence = cx.update(set_silent_meeting_point);
    let (window, shell) = open(tree.path(), cx).await;
    press(window, main_key!("alt-j"), cx);
    wait_for_label(window, "Code or link", cx);
    cx.simulate_input(window, "7k4m q2xp 9trd");
    press(window, "tab", cx);
    cx.simulate_input(window, "Jonas");
    press(window, "enter", cx);
    let visiting = cx.update(|cx| visit(shell.read(cx), cx));
    cx.update(|cx| {
        admit(&visiting, cx);
        // Pictures and words may come in any order.
        send_slide(&visiting, whole(2, Detail::Full), "Say hello", cx);
        show(&visiting, (2, 9), has_control, cx);
    });
    wait_for_label(window, "Slide 3", cx);
    Seat {
        window,
        shell,
        visiting,
        _silence: silence,
    }
}

fn shows(window: AnyWindowHandle, label: &str, cx: &mut TestAppContext) -> bool {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        !window.find_all_by_label(label).is_empty()
    })
    .unwrap()
}

#[gpui_kit::test]
async fn a_guest_sees_slides_and_notes_in_a_tab(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let seat = sit(&tree, false, cx).await;
    // What is told about many slides is shown at once, after a moment.
    cx.executor().advance_clock(Duration::from_millis(100));
    wait_for_label(seat.window, "Say hello", cx);
    assert_eq!(tabs(&seat.shell, cx).0[1], "Presentation of Asha");
    assert!(shows(seat.window, "Asha (host) has control", cx));
    assert!(!shows(seat.window, "Next slide", cx));
    let status = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.update_window(seat.window, |_, window, cx| {
            window.draw(cx).clear(cx);
            let slides = window.try_find_by_label("Slides loaded");
            slides.and_then(|it| it.value().map(ToString::to_string))
        })
        .unwrap()
    };
    assert_eq!(status(cx).as_deref(), Some("Slides loaded 1 of 9"));
    cx.update(|cx| {
        for slide in 0..9 {
            send_slide(&seat.visiting, whole(slide, Detail::Full), "", cx);
        }
    });
    assert_eq!(status(cx), None);
}

/// What the guest does goes to the speaker first. Only what the speaker says changes the
/// slide.
#[gpui_kit::test]
async fn a_guest_with_control_asks_for_slides(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let seat = sit(&tree, true, cx).await;
    wait_for_label(seat.window, "You have control", cx);
    press(seat.window, "right", cx);
    let waits = "Waiting for the speaker’s computer";
    assert!(shows(seat.window, "3 / 9", cx) && !shows(seat.window, waits, cx));
    // The press has reached the rules, which wait for an answer.
    cx.executor().advance_clock(Duration::from_millis(1100));
    assert!(shows(seat.window, waits, cx));
    cx.update(|cx| show(&seat.visiting, (3, 9), true, cx));
    assert!(shows(seat.window, "4 / 9", cx));
}

/// Tools are only there if the Onyx of the speaker can draw for guests.
#[gpui_kit::test]
async fn a_guest_sees_what_is_drawn(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let seat = sit(&tree, true, cx).await;
    assert!(!shows(seat.window, "Pen", cx));
    let words = Mark::Text {
        at: Place(2000, 2000),
        words: "Look here".to_owned(),
        tint: Tint::Blue,
        height: 3240,
        length: 14_000,
    };
    let marks = Change::Marks {
        slide: 2,
        at: 0,
        gone: 0,
        marks: vec![words],
    };
    cx.update(|cx| draw(&seat.visiting, vec![Change::Blank, marks], cx));
    assert!(shows(seat.window, "Look here", cx));
    assert!(shows(seat.window, "Pen", cx));
    press(seat.window, "d", cx);
    assert!(shows(seat.window, "Undo", cx));
    cx.update(|cx| show(&seat.visiting, (2, 9), false, cx));
    assert!(shows(seat.window, "Look here", cx) && !shows(seat.window, "Pen", cx));
}

#[gpui_kit::test]
async fn the_connection_is_told_in_the_status_bar(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let seat = sit(&tree, false, cx).await;
    cx.update(|cx| measure(&seat.visiting, 42, cx));
    click(seat.window, "Good connection, 42 ms, direct", cx);
    wait_for_label(
        seat.window,
        "Connection to the speaker: good connection, direct",
        cx,
    );
    cx.update(|cx| lose(&seat.visiting, onyx_guests::Gone::Broken, cx));
    wait_for_label(seat.window, "Connection lost. Reconnecting", cx);
    wait_for_label(seat.window, "Not connected", cx);
}

#[gpui_kit::test]
async fn closing_the_tab_ends_the_visit(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let seat = sit(&tree, false, cx).await;
    press(seat.window, main_key!("w"), cx);
    assert_eq!(tabs(&seat.shell, cx).0.len(), 1);
    cx.run_until_parked();
    assert!(cx.update(|cx| seat.visiting.read(cx).state().is_none()));
}

/// There is one tab for it, which is neither opened again nor at the next start.
#[gpui_kit::test]
async fn a_visit_ends_with_its_tab(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let seat = sit(&tree, false, cx).await;
    press(seat.window, "ctrl-tab", cx);
    assert_eq!(tabs(&seat.shell, cx).1, 0);
    press(seat.window, main_key!("alt-j"), cx);
    assert_eq!(
        (tabs(&seat.shell, cx).0.len(), tabs(&seat.shell, cx).1),
        (2, 1)
    );
    click(seat.window, "Leave", cx);
    wait_for_label(seat.window, "Change code or name", cx);
    assert_eq!(tabs(&seat.shell, cx).0[1], "Join a presentation");
    click(seat.window, "Ask again", cx);
    press(seat.window, main_key!("w"), cx);
    assert_eq!(tabs(&seat.shell, cx).0.len(), 1);
    press(seat.window, main_key!("shift-t"), cx);
    let contents = cx.update(|cx| {
        let files = seat.shell.read(cx).files.read(cx);
        let tabs = files.workspace().read(cx).workspace();
        let tabs = tabs.map(|tab| tab.read(cx).content(cx));
        tabs.panes()
            .flat_map(|pane| pane.tabs.iter().cloned().collect::<Vec<_>>())
            .collect::<Vec<_>>()
    });
    assert_eq!(contents, [TabContent::Folder(tree.path())]);
}
