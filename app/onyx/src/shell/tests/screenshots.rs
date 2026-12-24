//! Saves pictures to look at; see `.agents/guides/testing.md`.

use std::path::PathBuf;

use gpui_kit::{
    Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, PlatformInput, Point, point,
    px, size,
};
use onyx_browse_ui::BrowseView;
use onyx_core::{ByteSize, Capacity, EntryName, Volume, VolumeKind};
use onyx_theme::Look;
use onyx_ui::testing::save_screenshot_after;
use onyx_workbench::Side;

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
    save_after(name, appearance, folder, prepare, |_, _| {});
}

fn save_after(
    name: &str,
    appearance: Appearance,
    folder: &AbsPath,
    prepare: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>),
    act: impl FnOnce(&mut Window, &mut App),
) {
    let file = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.screenshots"));
    let look = Look::strata(appearance);
    save_screenshot_after(
        &file.join(format!("{name}.png")),
        size(px(1200.0), px(720.0)),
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
            views.into_iter().all(|view| view.read(cx).is_settled())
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
        let view = files.view(cx).clone();
        view.update(cx, BrowseView::show_grid);
        files.split(Side::Bottom, window, cx);
    });
}

/// Takes the first tab of the left pane and does not let go.
fn hold_tab(target: Point<Pixels>, window: &mut Window, cx: &mut App) {
    hold(point(px(320.0), px(28.0)), target, window, cx);
}

/// Pulls from one point to another and does not let go.
fn hold(start: Point<Pixels>, target: Point<Pixels>, window: &mut Window, cx: &mut App) {
    window.dispatch_event(
        PlatformInput::MouseDown(MouseDownEvent {
            position: start,
            button: MouseButton::Left,
            click_count: 1,
            ..MouseDownEvent::default()
        }),
        cx,
    );
    for position in [start + point(px(8.0), px(0.0)), target, target] {
        window.dispatch_event(
            PlatformInput::MouseMove(MouseMoveEvent {
                position,
                pressed_button: Some(MouseButton::Left),
                ..MouseMoveEvent::default()
            }),
            cx,
        );
        window.draw(cx).clear(cx);
    }
}

// Several tests, because each picture takes more than a second and they can be
// drawn at the same time.

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_one_pane() {
    let tree = Tree::new(FILES);
    save(
        "shell-dark",
        Appearance::Dark,
        &tree.path(),
        |shell, window, cx| {
            for _ in 0..2 {
                shell.with_files(window, cx, Files::new_tab);
            }
        },
    );
    save("shell-light", Appearance::Light, &tree.path(), |_, _, _| {});
    save("grid", Appearance::Light, &tree.path(), |shell, _, cx| {
        let view = shell.files.read(cx).view(cx).clone();
        view.update(cx, BrowseView::show_grid);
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
fn save_screenshots_of_dragging() {
    let tree = Tree::new(FILES);
    let edge = point(px(1180.0), px(200.0));
    let strip = point(px(800.0), px(28.0));
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    save_after(
        "drag-edge",
        dark,
        &tree.path(),
        three_panes,
        |window, cx| {
            hold_tab(edge, window, cx);
        },
    );
    save_after(
        "drag-strip",
        light,
        &tree.path(),
        three_panes,
        |window, cx| {
            hold_tab(strip, window, cx);
        },
    );
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_frame() {
    let tree = Tree::new(FILES);
    let dark = Appearance::Dark;
    save("sidebar-closed", dark, &tree.path(), |shell, _, cx| {
        shell.toggle_sidebar(cx);
    });
    save("appearance", dark, &tree.path(), Shell::toggle_appearance);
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
fn save_screenshots_of_a_rubber_band() {
    let tree = Tree::new(FILES);
    save_after(
        "band-list",
        Appearance::Dark,
        &tree.path(),
        |_, _, _| {},
        |window, cx| {
            let start = point(px(700.0), px(620.0));
            hold(start, point(px(420.0), px(340.0)), window, cx);
        },
    );
    save_after(
        "band-grid",
        Appearance::Light,
        &tree.path(),
        |shell, _, cx| {
            let view = shell.files.read(cx).view(cx).clone();
            view.update(cx, BrowseView::show_grid);
        },
        |window, cx| {
            let start = point(px(420.0), px(180.0));
            hold(start, point(px(700.0), px(330.0)), window, cx);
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
