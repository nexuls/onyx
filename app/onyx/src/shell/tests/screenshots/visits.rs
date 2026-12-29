//! Pictures of the talk of somebody else, from the code to the last word.

use onyx_guests::Gone;
use onyx_guests::talk::{Change, Detail, Figure, Mark, Place, Tint};
use onyx_guests_ui::testing::pretended::{
    admit, draw, join, lose, measure, send_slide, show, signal,
};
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

/// What is drawn in the pictures, by hand and with tools. Slides are 960 points wide.
fn drawn(slide: u32) -> Vec<Change> {
    let width = 324;
    let around = (0..=40_u8).map(|i| {
        let (sin, cos) = (f64::from(i) * 0.16).sin_cos();
        #[expect(clippy::cast_possible_truncation, reason = "it is on the slide")]
        Place(
            (30_000.0 + cos * 14_000.0) as i32,
            (20_000.0 + sin * 8000.0) as i32,
        )
    });
    let marks = vec![
        Mark::Stroke {
            points: around.collect(),
            tint: Tint::Red,
            width,
        },
        Mark::Shape {
            figure: Figure::Arrow,
            from: Place(70_000, 42_000),
            to: Place(47_000, 27_000),
            tint: Tint::Blue,
            width,
        },
        Mark::Text {
            at: Place(62_000, 43_000),
            words: "Look here".to_owned(),
            tint: Tint::Blue,
            height: 3240,
            length: 15_000,
        },
    ];
    let marks = Change::Marks {
        slide,
        at: 0,
        gone: 0,
        marks,
    };
    let dots = Change::Dots {
        slide,
        speaker: None,
        guest: Some(Place(20_000, 40_000)),
    };
    vec![Change::Blank, marks, dots]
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
fn save_screenshots_of_drawing_in_a_visit() {
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    let large = (1280.0, 760.0);
    save_visit("visit-drawn", large, dark, |it, cx| {
        watch(it, false, cx);
        draw(it, drawn(1), cx);
    });
    for (name, room, look) in [
        ("visit-pen", large, light),
        ("visit-pen-narrow", (760.0, 800.0), dark),
    ] {
        save_visit(name, room, look, |it, cx| {
            watch(it, true, cx);
            draw(it, drawn(1), cx);
        });
    }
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
