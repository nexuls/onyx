//! Saves pictures of the dialogs to look at; see `.agents/guides/testing.md`.

use std::path::PathBuf;

use gpui_kit::{Keystroke, Window, px, size};
use onyx_core::{EntryName, StandardFolder, VolumeKind};
use onyx_picker::Choice;
use onyx_places::Places;
use onyx_theme::{Appearance, Look};
use onyx_ui::testing::save_screenshot_after;

use super::*;

const FILES: &[&str] = &[
    "Documents/",
    "Pictures/",
    "Projects/",
    "budget 2026.ods = numbers",
    "holiday-2.jpg = small",
    "holiday-10.jpg = a little larger",
    "notes.md = # Notes",
];

/// Places of nobody.
fn places(home: &AbsPath) -> Places {
    let below = |name: &str| home.join(&EntryName::parse(name).unwrap());
    Places {
        folders: vec![
            (StandardFolder::Home, home.clone()),
            (StandardFolder::Documents, below("Documents")),
            (StandardFolder::Downloads, below("Downloads")),
            (StandardFolder::Pictures, below("Pictures")),
        ],
        volumes: vec![Volume {
            name: "Camera".into(),
            folder: below("Camera"),
            kind: VolumeKind::Removable,
            capacity: None,
            release: Release::Eject(Device::named("camera")),
        }],
        dormant: Vec::new(),
    }
}

fn save(name: &str, question: &Question, keys: &'static [&'static str]) {
    for (appearance, suffix) in [(Appearance::Light, "light"), (Appearance::Dark, "dark")] {
        let tree = Tree::new(FILES);
        let (_program, closed) = async_channel::bounded(1);
        let (asked, _answered) = Asked::new(question.clone(), closed);
        let file = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.screenshots"));
        save_screenshot_after(
            &file.join(format!("picker-{name}-{suffix}.png")),
            size(px(900.0), px(600.0)),
            Look::strata(appearance),
            |window, cx| {
                keys::init(cx);
                let picker = PickerWindow::new(asked, beginning(tree.path()), window, cx);
                let places = places(&tree.path());
                picker.places.update(cx, |view, cx| view.show(places, cx));
                picker
            },
            PickerWindow::is_settled,
            |window: &mut Window, cx| {
                for key in keys.iter().copied() {
                    window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                }
            },
        )
        .unwrap();
    }
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_opening() {
    let mut asked = question(Wanted::Files(Count::Many));
    asked.filters = vec![
        FileFilter {
            title: "Pictures".into(),
            rules: vec![FilterRule::Name("*.jpg".into())],
        },
        only("All files", "*"),
    ];
    asked.choices = vec![Choice {
        id: "smaller".into(),
        title: "Make them smaller".into(),
        options: Vec::new(),
        now: "true".into(),
    }];
    save("open", &asked, &["end"]);
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_choosing_a_folder() {
    save("folder", &question(Wanted::Folders(Count::One)), &["home"]);
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_saving() {
    save("save", &question(Wanted::NewFile("letter.odt".into())), &[]);
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_quick_preview() {
    let asked = question(Wanted::Files(Count::One));
    save("peek", &asked, &["end", "space"]);
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_preview_beside() {
    let asked = question(Wanted::Files(Count::One));
    save("beside", &asked, &["end", "alt-p"]);
}
