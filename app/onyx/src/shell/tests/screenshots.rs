//! Saves pictures to look at; see `.agents/guides/testing.md`.

use std::path::PathBuf;

use gpui_kit::{Keystroke, Pixels, Size, px, size};
use onyx_browse::Column;
use onyx_browse_ui::BrowseView;
use onyx_core::{ByteSize, Capacity, Device, Lock, Release, Volume, VolumeKind};
use onyx_editor_ui::EditorView;
use onyx_theme::Look;
use onyx_ui::testing::save_screenshot_after;
use onyx_workbench::Side;

use super::drives::dormant;
use super::*;

mod apps;
mod archives;
mod aside;
mod dragging;
mod drives;
mod editing;
mod foot;
mod geode;
mod git;
mod insight;
#[cfg(unix)]
mod properties;
mod quick;
mod settings;
#[cfg(unix)]
mod shells;
mod talks;
mod themes;
mod transfers;
#[cfg(target_os = "linux")]
mod trash;
mod versions;
mod visits;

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
        release: match kind {
            VolumeKind::System | VolumeKind::Network => Release::Never,
            VolumeKind::Internal => Release::Unmount(Device::named(name)),
            VolumeKind::Removable => Release::Eject(Device::named(name)),
        },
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
            Volume {
                // All others are in it, so the foot of the sidebar has something to tell.
                folder: AbsPath::parse("/").unwrap_or_else(|_| folder.clone()),
                ..volume("File system", VolumeKind::System, Some((512, 180)))
            },
            volume("Backup", VolumeKind::Internal, Some((2000, 90))),
            volume("Camera", VolumeKind::Removable, Some((64, 41))),
            volume("nas", VolumeKind::Network, None),
        ],
        dormant: vec![
            dormant("Windows", Lock::Open),
            dormant("Private", Lock::Locked),
        ],
    }
}

fn save(
    name: &str,
    appearance: Appearance,
    folder: &AbsPath,
    prepare: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>),
) {
    save_after(name, appearance, folder, prepare, |_, _| {});
}

fn save_after(
    name: &str,
    appearance: Appearance,
    folder: &AbsPath,
    prepare: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>),
    act: impl FnOnce(&mut Window, &mut App),
) {
    let usual = size(px(1200.0), px(720.0));
    save_sized(name, usual, appearance, folder, prepare, act);
}

fn save_sized(
    name: &str,
    window: Size<Pixels>,
    appearance: Appearance,
    folder: &AbsPath,
    prepare: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>),
    act: impl FnOnce(&mut Window, &mut App),
) {
    save_when(name, window, appearance, folder, prepare, |_, _| true, act);
}

/// Waits for `ready` before it acts, and for the folders in any case.
fn save_when(
    name: &str,
    window: Size<Pixels>,
    appearance: Appearance,
    folder: &AbsPath,
    prepare: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>),
    ready: impl Fn(&Shell, &App) -> bool,
    act: impl FnOnce(&mut Window, &mut App),
) {
    let file = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.screenshots"));
    let look = Look::strata(appearance);
    save_screenshot_after(
        &file.join(format!("{name}.png")),
        window,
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
        |shell, cx| {
            let folders = shell.files.read(cx).workspace().read(cx).workspace();
            let views = folders.panes().map(|pane| pane.tabs.current());
            views.into_iter().all(|view| {
                let files = view.read(cx).files();
                files.is_none_or(|files| files.read(cx).is_settled())
            }) && ready(shell, cx)
        },
        act,
    )
    .unwrap();
}

/// Two tabs on the left, a grid at the top right, a list below it.
fn three_panes(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    shell.with_files(window, cx, |files, window, cx| {
        files.new_tab(window, cx);
        files.split(Side::Right, window, cx);
        let view = files.view(cx).unwrap().clone();
        view.update(cx, BrowseView::show_grid);
        files.split(Side::Bottom, window, cx);
    });
}

// Several tests, because each picture takes more than a second and they can be
// drawn at the same time.

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_one_pane() {
    let tree = Tree::new(FILES);
    save(
        "window-dark",
        Appearance::Dark,
        &tree.path(),
        |shell, window, cx| {
            for _ in 0..2 {
                shell.with_files(window, cx, Files::new_tab);
            }
        },
    );
    save(
        "window-light",
        Appearance::Light,
        &tree.path(),
        |_, _, _| {},
    );
    save(
        "many-tabs",
        Appearance::Dark,
        &tree.path(),
        |shell, window, cx| {
            for _ in 0..11 {
                shell.with_files(window, cx, Files::new_tab);
            }
        },
    );
    save("grid", Appearance::Light, &tree.path(), |shell, _, cx| {
        let view = shell.files.read(cx).view(cx).unwrap().clone();
        view.update(cx, BrowseView::show_grid);
    });
    save("columns", Appearance::Dark, &tree.path(), |shell, _, cx| {
        let view = shell.files.read(cx).view(cx).unwrap().clone();
        view.update(cx, |view, cx| {
            let mut settings = view.settings();
            // Too narrow for its texts, and wider than it has to be.
            let narrow = settings.columns.with(Column::Modified, 64);
            settings.columns = narrow.with(Column::Size, 200);
            view.show_as(settings, cx);
        });
    });
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_panes() {
    let tree = Tree::new(FILES);
    save("panes-dark", Appearance::Dark, &tree.path(), three_panes);
    save("panes-light", Appearance::Light, &tree.path(), three_panes);
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_frame() {
    let tree = Tree::new(FILES);
    let dark = Appearance::Dark;
    save("sidebar-closed", dark, &tree.path(), |shell, _, cx| {
        shell.toggle_sidebar(cx);
    });
    save("sidebar-narrow", dark, &tree.path(), |shell, _, cx| {
        shell.change_sidebar(cx, |sidebar| sidebar.drag_to(180.0));
    });
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_keyboard_focus() {
    let tree = Tree::new(FILES);
    let nothing = |_: &mut Shell, _: &mut Window, _: &mut Context<Shell>| {};
    save_after(
        "keys-sidebar",
        Appearance::Dark,
        &tree.path(),
        nothing,
        |window, cx| {
            bind_keys(cx);
            for key in ["shift-f9", "down", "down"] {
                window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                window.draw(cx).clear(cx);
            }
        },
    );
    save_after(
        "keys-header",
        Appearance::Light,
        &tree.path(),
        nothing,
        |window, cx| {
            bind_keys(cx);
            window.dispatch_keystroke(Keystroke::parse("down").unwrap(), cx);
            // Tab belongs to the root of a real window, which is missing here.
            window.focus_next(cx);
        },
    );
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_folders_without_a_list() {
    let tree = Tree::new(&[]);
    let hidden = Tree::new(&[".secret = 1"]);
    let missing = AbsPath::parse(tree.at("missing")).unwrap();
    save("folder-empty", Appearance::Dark, &tree.path(), |_, _, _| {});
    save(
        "folder-hidden",
        Appearance::Light,
        &hidden.path(),
        |_, _, _| {},
    );
    save("folder-missing", Appearance::Dark, &missing, |_, _, _| {});
}
