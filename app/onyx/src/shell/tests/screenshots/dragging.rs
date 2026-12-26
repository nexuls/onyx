//! Pictures of what is shown while the pointer drags something, or is above it.

use gpui_kit::{MouseButton, MouseDownEvent, MouseMoveEvent, PlatformInput, Point, point};

use super::*;

/// Takes the first tab of the left pane and does not let go.
fn hold_tab(target: Point<Pixels>, window: &mut Window, cx: &mut App) {
    hold(point(px(320.0), px(28.0)), target, window, cx);
}

/// Pulls from one point to another and does not let go.
pub(super) fn hold(start: Point<Pixels>, target: Point<Pixels>, window: &mut Window, cx: &mut App) {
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
            let view = shell.files.read(cx).view(cx).unwrap().clone();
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
fn save_screenshots_of_files_in_hand() {
    let tree = Tree::new(FILES);
    for (name, look, target) in [
        (
            "files-folder",
            Appearance::Dark,
            point(px(420.0), px(180.0)),
        ),
        (
            "files-place",
            Appearance::Light,
            point(px(100.0), px(137.0)),
        ),
    ] {
        save_after(
            name,
            look,
            &tree.path(),
            |shell, _, cx| {
                let view = shell.files.read(cx).view(cx).unwrap().clone();
                let names = ["song.flac", "video.mkv"];
                let names = names.map(|name| EntryName::parse(name).unwrap());
                view.update(cx, |view, cx| view.choose(names, cx));
            },
            |window, cx| {
                let row = window.find_by_label("video.mkv").bounds().center();
                hold(row, target, window, cx);
            },
        );
    }
}

/// Above a tab that lies beside the one on screen, whose edges it must not touch.
#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_a_tab_below_the_pointer() {
    let tree = Tree::new(FILES);
    for (name, look) in [
        ("tab-hover-dark", Appearance::Dark),
        ("tab-hover-light", Appearance::Light),
    ] {
        let add_tabs = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
            shell.files.update(cx, |files, cx| {
                files.new_tab(window, cx);
                files.new_tab(window, cx);
                let middle = files.tabs(cx)[1].clone();
                files.show(&middle, window, cx);
            });
        };
        save_after(name, look, &tree.path(), add_tabs, |window, cx| {
            cx.set_reduce_motion(true);
            for x in [310.0, 320.0, 320.0] {
                let position = point(px(x), px(28.0));
                let pointer = MouseMoveEvent {
                    position,
                    ..MouseMoveEvent::default()
                };
                window.dispatch_event(PlatformInput::MouseMove(pointer), cx);
                window.draw(cx).clear(cx);
            }
        });
    }
}
