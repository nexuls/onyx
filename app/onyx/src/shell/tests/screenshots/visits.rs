//! Pictures of the talk of somebody else, from the code to the last word.

use onyx_guests::Gone;
use onyx_guests::talk::Detail;
use onyx_guests_ui::testing::pretended::{admit, join, lose, measure, send_slide, show, signal};
use onyx_guests_ui::testing::set_silent_meeting_point;
use onyx_guests_ui::{Front, Visiting};
use onyx_preview::testing::read_here;

use super::super::visits::{visit, whole};
use super::*;

const NOTE: &str =
    "Begin with the harbour, and name the two ships.\n\nThen ask who has been there.";

fn save_visit(
    name: &str,
    room: (f32, f32),
    look: Appearance,
    happen: impl FnOnce(&Entity<Visiting>, &mut App),
) {
    read_here();
    let tree = Tree::new(&[]);
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        crate::keys::init(cx);
        std::mem::forget(set_silent_meeting_point(cx));
        shell.with_files(window, cx, Files::join_presentation);
        happen(&visit(shell, cx), cx);
    };
    let ready = |shell: &Shell, cx: &App| {
        let tab = shell.files.read(cx).current(cx).read(cx);
        tab.visit().is_some_and(|it| it.read(cx).is_settled(cx))
    };
    let window = size(px(room.0), px(room.1));
    save_when(name, window, look, &tree.path(), prepare, ready, |_, _| {});
}

fn watch(visiting: &Entity<Visiting>, has_control: bool, cx: &mut App) {
    join(visiting, "Jonas", cx);
    admit(visiting, cx);
    show(visiting, (1, 4), has_control, cx);
    for slide in 0..3 {
        send_slide(visiting, whole(slide, Detail::Full), NOTE, cx);
        send_slide(visiting, whole(slide, Detail::Small), NOTE, cx);
    }
    measure(visiting, 42, cx);
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_way_into_a_talk() {
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    save_visit("visit-door", (1100.0, 700.0), dark, |_, _| {});
    save_visit("visit-door-light", (520.0, 480.0), light, |_, _| {});
    save_visit("visit-nobody", (1100.0, 700.0), light, |it, cx| {
        join(it, "Jonas", cx);
        lose(it, Gone::Nobody, cx);
    });
    save_visit("visit-left", (1100.0, 700.0), dark, |it, cx| {
        watch(it, false, cx);
        it.update(cx, |it, cx| it.leave(cx).detach());
    });
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_a_visit() {
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    let large = (1280.0, 760.0);
    save_visit("visit-watching", large, dark, |it, cx| watch(it, false, cx));
    save_visit("visit-control", large, light, |it, cx| watch(it, true, cx));
    save_visit("visit-signal", large, light, |it, cx| {
        watch(it, false, cx);
        signal(it, "Mira", 2, cx);
    });
    save_visit("visit-guests", large, dark, |it, cx| {
        watch(it, true, cx);
        it.update(cx, |it, cx| it.turn_to(Front::Guests, cx));
    });
    save_visit("visit-narrow", (760.0, 800.0), light, |it, cx| {
        watch(it, true, cx);
        lose(it, Gone::Broken, cx);
    });
}
