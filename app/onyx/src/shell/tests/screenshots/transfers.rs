//! Pictures of changing files: the menu, a new name, and the questions.

use gpui_kit::{MouseButton, MouseDownEvent, PlatformInput, point};
use onyx_core::NonEmpty;
use onyx_transfer::Request;

use super::*;

const USUAL: Size<Pixels> = size(px(1200.0), px(720.0));

fn keys(keys: &[&'static str], window: &mut Window, cx: &mut App) {
    bind_keys(cx);
    for key in keys {
        window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
        window.draw(cx).clear(cx);
    }
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_menu_and_a_new_name() {
    let tree = Tree::new(FILES);
    let nothing = |_: &mut Shell, _: &mut Window, _: &mut Context<Shell>| {};
    for (name, appearance, place) in [
        ("menu-file", Appearance::Dark, point(px(420.0), px(290.0))),
        (
            "menu-folder",
            Appearance::Light,
            point(px(700.0), px(650.0)),
        ),
    ] {
        save_after(name, appearance, &tree.path(), nothing, |window, cx| {
            bind_keys(cx);
            let press = PlatformInput::MouseDown(MouseDownEvent {
                position: place,
                button: MouseButton::Right,
                click_count: 1,
                ..MouseDownEvent::default()
            });
            window.dispatch_event(press, cx);
        });
    }
    save_after(
        "cut",
        Appearance::Light,
        &tree.path(),
        nothing,
        |window, cx| {
            keys(&["end", "shift-up", "shift-up"], window, cx);
            keys(&[main_key!("x"), "home"], window, cx);
        },
    );
    save_after(
        "rename-list",
        Appearance::Dark,
        &tree.path(),
        nothing,
        |window, cx| keys(&["down", "down", "end", "up", "f2"], window, cx),
    );
    save_after(
        "rename-grid",
        Appearance::Light,
        &tree.path(),
        |shell, _, cx| {
            let view = shell.files.read(cx).view(cx).unwrap().clone();
            view.update(cx, BrowseView::show_grid);
        },
        |window, cx| keys(&["down", "right", "f2"], window, cx),
    );
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_questions() {
    let asks = |shell: &Shell, cx: &App| shell.questions.read(cx).asks();
    let copy = |names: [&'static str; 2]| {
        move |shell: &mut Shell, _: &mut Window, cx: &mut Context<Shell>| {
            let folder = shell
                .files
                .read(cx)
                .view(cx)
                .unwrap()
                .read(cx)
                .folder()
                .clone();
            let path = |name: &str| folder.join(&EntryName::parse(name).unwrap());
            let request = Request::Copy {
                items: NonEmpty::one(path(names[0])),
                into: path(names[1]),
            };
            shell
                .transfers
                .update(cx, |model, cx| model.run(request, cx));
        }
    };
    let tree = Tree::new(FILES);
    tree.write("Documents/notes.md", "# Older notes, but longer");
    tree.write("Documents/Pictures/a.jpg", "");
    for (name, appearance, names) in [
        ("conflict-file", Appearance::Dark, ["notes.md", "Documents"]),
        (
            "conflict-folder",
            Appearance::Light,
            ["Pictures", "Documents"],
        ),
    ] {
        let prepare = copy(names);
        save_when(
            name,
            USUAL,
            appearance,
            &tree.path(),
            prepare,
            asks,
            |_, _| {},
        );
    }
    save_when(
        "delete",
        USUAL,
        Appearance::Light,
        &tree.path(),
        |shell, _, cx| {
            let folder = shell
                .files
                .read(cx)
                .view(cx)
                .unwrap()
                .read(cx)
                .folder()
                .clone();
            let names = FILES.iter().filter_map(|line| line.split(" = ").next());
            let names = names.filter_map(|name| EntryName::parse(name).ok());
            let items = NonEmpty::from_items(names.map(|name| folder.join(&name))).unwrap();
            shell
                .transfers
                .update(cx, |model, cx| model.delete_for_good(items, cx));
        },
        asks,
        |_, _| {},
    );
}
