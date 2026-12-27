//! Pictures of the properties.

use gpui_kit::{MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput};
use onyx_core::NonEmpty;
use onyx_properties_ui::Page;

use super::super::properties::are_read;
use super::*;

/// Opens the dialog about these files, and clicks at some things in it.
fn save_page(
    name: &str,
    look: Appearance,
    tree: &Tree,
    names: &[&str],
    page: Page,
    clicks: &[&str],
) {
    let items = names
        .iter()
        .map(|name| AbsPath::parse(tree.at(name)).unwrap());
    let items = NonEmpty::from_items(items).unwrap();
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        shell.apps = OwnApp::new(onyx_apps::service(), onyx_apps::Elsewhere::default());
        shell.show_properties(items, page, window, cx);
    };
    let act = |window: &mut Window, cx: &mut App| {
        bind_keys(cx);
        window.draw(cx).clear(cx);
        for label in clicks {
            let position = window.find_by_label(label).bounds().center();
            let button = MouseButton::Left;
            let down = MouseDownEvent {
                button,
                position,
                click_count: 1,
                ..MouseDownEvent::default()
            };
            window.dispatch_event(PlatformInput::MouseDown(down), cx);
            let up = MouseUpEvent {
                button,
                position,
                click_count: 1,
                ..MouseUpEvent::default()
            };
            window.dispatch_event(PlatformInput::MouseUp(up), cx);
            window.draw(cx).clear(cx);
        }
        // Folders are added up and checksums computed beside the interface.
        std::thread::sleep(std::time::Duration::from_millis(200));
    };
    let usual = size(px(900.0), px(720.0));
    save_when(name, usual, look, &tree.path(), prepare, are_read, act);
}

fn tree() -> Tree {
    let tree = Tree::new(FILES);
    tree.write("project/src/main.rs", "fn main() {}");
    tree.write("project/Cargo.toml", "[package]");
    for (name, mode) in [("notes.md", 0o644), ("main.rs", 0o600), ("project", 0o755)] {
        tree.chmod(name, mode);
    }
    tree.link("latest", "project/src");
    tree
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_properties() {
    let tree = tree();
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    let save = |name, look, names, page| save_page(name, look, &tree, names, page, &[]);
    save("properties-file", dark, &["notes.md"], Page::General);
    save(
        "properties-many",
        light,
        &["notes.md", "project", "latest"],
        Page::General,
    );
    save("properties-link", dark, &["latest"], Page::Permissions);
    save(
        "properties-checksums",
        light,
        &["notes.md"],
        Page::Checksums,
    );
    save("properties-details", dark, &["notes.md"], Page::Details);
    save(
        "properties-details-folder",
        light,
        &["project"],
        Page::Details,
    );
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_permissions() {
    let tree = tree();
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    let files = ["notes.md", "main.rs"];
    save_page(
        "permissions-files",
        dark,
        &tree,
        &files,
        Page::Permissions,
        &[],
    );
    save_page(
        "permissions-folder",
        light,
        &tree,
        &["project"],
        Page::Permissions,
        &[],
    );
    let clicks = [
        "Change what is inside as well",
        "Folders: Everyone else can change",
        "Files inside: Everyone else can read",
    ];
    save_page(
        "permissions-inside",
        dark,
        &tree,
        &["project"],
        Page::Permissions,
        &clicks,
    );
}
