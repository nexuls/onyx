//! Pictures of the speaker view, in wide panes and in small ones.

use onyx_guests_ui::testing::{
    admit, ask, knock, measure, meet, open_panel, set_silent_meeting_point, show_connections,
    signal, turn_to_notes,
};
use onyx_preview::testing::{FakeOffice, pdf, read_here, set_office, slides};

use super::*;

const NOTES: &[&str] = &[
    "Say hello, and wait until everybody sits.",
    "Begin with the harbour, and name the two ships.\n\nThen ask who has been there.",
    "The numbers are from last year.",
    "Thank everybody.",
];

fn save_talk(name: &str, room: (f32, f32), look: Appearance, file: &str, keys: &'static str) {
    save_talk_after(name, room, look, file, keys, |_| {});
}

/// The same after something else has happened.
fn save_talk_after(
    name: &str,
    room: (f32, f32),
    look: Appearance,
    file: &str,
    keys: &'static str,
    happen: fn(&mut App),
) {
    read_here();
    let tree = Tree::new(&[]);
    tree.write("paper.pdf", &pdf(12));
    tree.write_bytes("talk.odp", &slides(NOTES));
    set_office(tree.path().as_path(), FakeOffice::Makes(pdf(4)));
    let path = AbsPath::parse(tree.at(file)).unwrap();
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        // A picture needs none of the keys otherwise.
        crate::keys::init(cx);
        shell.with_files(window, cx, |files, window, cx| {
            files.open_file(path.clone(), window, cx);
        });
        cx.spawn_in(window, async move |shell, cx| {
            let mut is_on = false;
            while !is_on {
                let pause = std::time::Duration::from_millis(5);
                cx.background_executor().timer(pause).await;
                let pressed = cx.update(|window, cx| {
                    window.dispatch_keystroke(Keystroke::parse("f5").unwrap(), cx);
                });
                let looked = shell.update_in(cx, |shell, _, cx| {
                    pressed.unwrap();
                    shell.files.read(cx).current(cx).read(cx).is_presenting(cx)
                });
                is_on = looked.unwrap_or(true);
            }
            let _ = cx.update(|window, cx| {
                for key in keys.split_whitespace() {
                    window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                }
                happen(cx);
            });
        })
        .detach();
    };
    let ready = |shell: &Shell, cx: &App| {
        let tab = shell.files.read(cx).current(cx).read(cx);
        let viewer = tab.viewer().filter(|_| tab.is_presenting(cx));
        viewer.is_some_and(|viewer| viewer.read(cx).is_settled(cx))
    };
    let window = size(px(room.0), px(room.1));
    save_when(name, window, look, &tree.path(), prepare, ready, |_, _| {});
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_speaker_view() {
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    save_talk("talk-dark", (1280.0, 760.0), dark, "talk.odp", "right");
    save_talk("talk-light", (1280.0, 760.0), light, "talk.odp", "right d");
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_speaker_view_with_all_slides() {
    let dark = Appearance::Dark;
    save_talk("talk-strip", (1280.0, 760.0), dark, "paper.pdf", "right s");
    save_talk("talk-grid", (1280.0, 760.0), dark, "paper.pdf", "g");
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_a_small_speaker_view() {
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    save_talk("talk-narrow", (760.0, 800.0), light, "talk.odp", "right");
    save_talk("talk-low", (1000.0, 340.0), dark, "talk.odp", "b");
    save_talk("talk-small", (700.0, 480.0), dark, "paper.pdf", "");
}

/// Shares the talk, with nobody there.
fn share(cx: &mut App) {
    // For as long as the pictures are made.
    std::mem::forget(set_silent_meeting_point(cx));
    let sharing = crate::sharing::guests(cx).unwrap();
    open_panel(&sharing, cx);
    meet(&sharing, cx);
}

/// Three guests are in, and one waits.
fn share_with_guests(cx: &mut App) {
    share(cx);
    let sharing = crate::sharing::guests(cx).unwrap();
    for (line, name) in (1..).zip(["Mira", "Jonas Albrecht", "Phone at the back"]) {
        knock(&sharing, line, name, cx);
        admit(&sharing, name, line == 1, cx);
        measure(
            &sharing,
            line,
            [42, 210, 640][usize::try_from(line).unwrap() - 1],
            cx,
        );
    }
    ask(&sharing, 2, cx);
    knock(&sharing, 4, "Tomoko", cx);
}

/// The same, seen from the notes.
fn share_and_read(cx: &mut App) {
    share_with_guests(cx);
    turn_to_notes(&crate::sharing::guests(cx).unwrap(), cx);
}

/// Two of them tell something.
fn share_and_signal(cx: &mut App) {
    share_and_read(cx);
    let sharing = crate::sharing::guests(cx).unwrap();
    signal(&sharing, 3, "Louder, please", cx);
    signal(&sharing, 2, "5 minutes left", cx);
}

/// All numbers are open.
fn share_and_measure(cx: &mut App) {
    share_and_read(cx);
    show_connections(&crate::sharing::guests(cx).unwrap(), cx);
}

fn share_nowhere(cx: &mut App) {
    let sharing = crate::sharing::guests(cx).unwrap();
    open_panel(&sharing, cx);
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_a_shared_talk() {
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    let (large, odp) = ((1280.0, 760.0), "talk.odp");
    save_talk_after("guests-none", large, dark, odp, "right", share);
    save_talk_after("guests-dark", large, dark, odp, "right", share_with_guests);
    save_talk_after(
        "guests-light",
        large,
        light,
        odp,
        "right",
        share_with_guests,
    );
    save_talk_after("guests-notes", large, dark, odp, "right", share_and_read);
    save_talk_after("signals-dark", large, dark, odp, "right", share_and_signal);
    save_talk_after("signals-light", large, light, odp, "g", share_and_signal);
    let tall = (1280.0, 1100.0);
    save_talk_after("guests-lines", tall, dark, odp, "right", share_and_measure);
    save_talk_after("guests-nowhere", large, light, odp, "", share_nowhere);
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_a_small_shared_talk() {
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    let odp = "talk.odp";
    save_talk_after(
        "guests-narrow",
        (760.0, 800.0),
        light,
        odp,
        "",
        share_with_guests,
    );
    save_talk_after(
        "guests-narrow-notes",
        (760.0, 800.0),
        dark,
        odp,
        "",
        share_and_read,
    );
    save_talk_after(
        "guests-low",
        (1000.0, 340.0),
        dark,
        odp,
        "",
        share_with_guests,
    );
    save_talk_after("guests-small", (700.0, 480.0), dark, "paper.pdf", "", share);
}
