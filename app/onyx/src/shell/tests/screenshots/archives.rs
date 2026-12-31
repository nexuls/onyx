//! Pictures of archives: what is in them, and the questions about them.

use std::ops::ControlFlow;

use onyx_archive_ui::ArchiveView;

use super::super::super::dialog::Content;
use super::super::archives::{pretend, zip};
use super::*;

/// A job that waits for the answer. It ends with the window.
fn save_question(name: &str, look: Appearance, ask: fn(&onyx_archive_ui::Asker, &AbsPath)) {
    let tree = Tree::new(FILES);
    let archive = AbsPath::parse(tree.at("Archive.zip")).unwrap();
    save_when(
        name,
        size(px(1200.0), px(720.0)),
        look,
        &tree.path(),
        move |shell, _, _| {
            let asker = shell.archives.asker.clone();
            std::thread::spawn(move || ask(&asker, &archive));
        },
        |shell, _| matches!(shell.content(), Some(Content::Archive(_))),
        |_, _| {},
    );
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_archives() {
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    save_question("archive-password", dark, |asker, archive| {
        asker.password(archive, false, &|| ControlFlow::Continue(()));
    });
    save_question("archive-password-wrong", light, |asker, archive| {
        asker.password(archive, true, &|| ControlFlow::Continue(()));
    });
    save_question("archive-bomb", light, |asker, archive| {
        let size = ByteSize::new(10_400_000_000);
        asker.accepts(archive, size, &|| ControlFlow::Continue(()));
    });
    let tree = Tree::new(FILES);
    let compress = |name, look, keys: &'static [&'static str]| {
        save_after(
            name,
            look,
            &tree.path(),
            |_, _, _| {},
            move |window, cx| {
                bind_keys(cx);
                for key in [&["down", "shift-down", "ctrl-alt-c"], keys].concat() {
                    window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                    window.draw(cx).clear(cx);
                }
            },
        );
    };
    compress("compress-light", light, &[]);
    compress("compress-dark", dark, &["ctrl-a", "a", "/", "b"]);
}

const PHOTOS: &[(&str, &str)] = &[
    ("Photos/Hills/north.jpg", "a picture of hills"),
    ("Photos/Hills/south.jpg", "another picture"),
    ("Photos/Hills/valley/river.jpg", "water"),
    ("Photos/index.html", "<p>All of them</p>"),
    ("Photos/song.mp3", "la la"),
    ("Projects/onyx/main.rs", "fn main() {}"),
    ("notes.md", "# Stones"),
    ("table.csv", "a,b,c"),
    ("backup.tar.gz", "smaller"),
];

/// The archive in the tab in front, once it was read.
fn in_tab<'a>(shell: &Shell, cx: &'a App) -> Option<&'a ArchiveView> {
    let tab = shell.files.read(cx).current(cx).read(cx);
    tab.archive()
        .map(|view| view.read(cx))
        .filter(|view| view.is_settled())
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_looking_inside() {
    pretend();
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    let tree = Tree::new(FILES);
    tree.write_bytes("Holiday.zip", &zip(PHOTOS, None));
    tree.write_bytes("Secret.zip", &zip(PHOTOS, Some(b"stone")));
    tree.write_bytes("Broken.zip", b"PK\x03\x04 and then nothing");
    let inside = |name, look, file: &str, keys: &'static [&'static str]| {
        let file = AbsPath::parse(tree.at(file)).unwrap();
        save_when(
            name,
            size(px(1200.0), px(720.0)),
            look,
            &tree.path(),
            move |shell, window, cx| {
                shell.with_files(window, cx, |files, window, cx| {
                    files.look_inside(file, window, cx);
                });
            },
            |shell, cx| in_tab(shell, cx).is_some(),
            move |window, cx| {
                bind_keys(cx);
                window.draw(cx).clear(cx);
                for key in keys {
                    window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                    window.draw(cx).clear(cx);
                }
            },
        );
    };
    inside("archive-inside-light", light, "Holiday.zip", &["down"]);
    inside(
        "archive-inside-dark",
        dark,
        "Secret.zip",
        &["down", "enter", "down", "shift-down"],
    );
    inside(
        "archive-inside-find",
        dark,
        "Holiday.zip",
        &["ctrl-f", "j", "p", "g"],
    );
    inside("archive-inside-broken", light, "Broken.zip", &[]);
    for (name, look) in [("aside-archive-light", light), ("aside-archive-dark", dark)] {
        super::aside::save_chosen(name, 1200.0, look, &tree, &["Holiday.zip"]);
    }
}
