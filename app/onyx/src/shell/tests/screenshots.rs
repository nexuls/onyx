//! Saves pictures to look at; see `.agents/guides/testing.md`.

use std::path::PathBuf;

use gpui_kit::{px, size};
use onyx_browse_ui::BrowseView;
use onyx_core::{ByteSize, Capacity, EntryName, StandardFolder, Volume, VolumeKind};
use onyx_places::Places;
use onyx_theme::Look;
use onyx_ui::testing::save_screenshot_when;

use super::*;

const FILES: &[&str] = &[
    "Documents/",
    "Music/",
    "Pictures/",
    "Projects/",
    ".config/",
    "Archive.zip = PK",
    "budget 2026.ods = numbers",
    "holiday-2.jpg = small",
    "holiday-10.jpg = a little larger",
    "main.rs = fn main() {}",
    "notes.md = # Notes",
    "A very long name that does not fit in the column and is shortened in its middle.pdf = %PDF",
    "song.flac = la la la",
    "video.mkv = moving pictures",
];

/// Places of nobody, with drives of every kind.
fn places(folder: &AbsPath) -> Places {
    let below = |name: &str| folder.join(&EntryName::parse(name).unwrap());
    let gigabytes = |count: u64| ByteSize::new(count * 1_000_000_000);
    let volume = |name: &str, kind, space: Option<(u64, u64)>| Volume {
        name: name.into(),
        folder: below(name),
        kind,
        capacity: space
            .map(|(total, free)| Capacity::parse(gigabytes(total), gigabytes(free)).unwrap()),
    };
    let mut folders = vec![(StandardFolder::Home, folder.clone())];
    for (kind, name) in [
        (StandardFolder::Desktop, "Desktop"),
        (StandardFolder::Documents, "Documents"),
        (StandardFolder::Downloads, "Downloads"),
        (StandardFolder::Music, "Music"),
        (StandardFolder::Pictures, "Pictures"),
        (StandardFolder::Videos, "Videos"),
    ] {
        folders.push((kind, below(name)));
    }
    Places {
        folders,
        volumes: vec![
            volume("File system", VolumeKind::System, Some((512, 180))),
            volume("Backup", VolumeKind::Internal, Some((2000, 90))),
            volume("Camera", VolumeKind::Removable, Some((64, 41))),
            volume("nas", VolumeKind::Network, None),
        ],
    }
}

fn save(
    name: &str,
    appearance: Appearance,
    folder: &AbsPath,
    prepare: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>),
) {
    let file = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.screenshots"));
    let look = Look::strata(appearance);
    save_screenshot_when(
        &file.join(format!("{name}.png")),
        size(px(1000.0), px(640.0)),
        look.clone(),
        |window, cx| {
            let service = onyx_platform::themes::service().into();
            let mut shell = shell(service, folder, window, cx);
            onyx_ui::set_look(look, cx);
            let places = places(folder);
            shell.places.update(cx, |view, cx| view.show(places, cx));
            prepare(&mut shell, window, cx);
            shell
        },
        |shell, cx| shell.files.read(cx).view().read(cx).is_settled(),
    )
    .unwrap();
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots() {
    let tree = Tree::new(FILES);
    let empty = Tree::new(&[]);
    let hidden = Tree::new(&[".secret = 1"]);
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    save("shell-dark", dark, &tree.path(), |shell, window, cx| {
        for _ in 0..2 {
            shell.with_files(window, cx, Files::new_tab);
        }
    });
    save("shell-light", light, &tree.path(), |_, _, _| {});
    save("grid", light, &tree.path(), |shell, _, cx| {
        let view = shell.files.read(cx).view().clone();
        view.update(cx, BrowseView::show_grid);
    });
    save("folder-empty", dark, &empty.path(), |_, _, _| {});
    save("folder-hidden", light, &hidden.path(), |_, _, _| {});
    let missing = AbsPath::parse(tree.at("missing")).unwrap();
    save("folder-missing", dark, &missing, |_, _, _| {});
    save("appearance", dark, &tree.path(), Shell::toggle_appearance);
}
