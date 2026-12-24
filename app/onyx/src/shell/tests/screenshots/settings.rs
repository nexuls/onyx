//! Pictures of the settings dialog.

use super::*;
use crate::settings::Page;

fn open_at(page: Page) -> impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>) {
    move |shell, window, cx| {
        bind_keys(cx);
        shell.open_settings(Some(page), window, cx);
    }
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_settings_in_the_dark() {
    let tree = Tree::new(FILES);
    for (name, page) in [
        ("settings-appearance", Page::Appearance),
        ("settings-shortcuts", Page::Shortcuts),
    ] {
        save(name, Appearance::Dark, &tree.path(), open_at(page));
    }
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_settings_in_the_light() {
    let tree = Tree::new(FILES);
    for (name, page) in [
        ("settings-files", Page::Files),
        ("settings-icons", Page::Icons),
    ] {
        save(name, Appearance::Light, &tree.path(), open_at(page));
    }
    save_after(
        "settings-search",
        Appearance::Light,
        &tree.path(),
        open_at(Page::Appearance),
        |window, cx| {
            for key in ["t", "a", "b", "enter"] {
                window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                window.draw(cx).clear(cx);
            }
        },
    );
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_settings_in_a_narrow_window() {
    let tree = Tree::new(FILES);
    save_sized(
        "settings-narrow",
        size(px(480.0), px(560.0)),
        Appearance::Dark,
        &tree.path(),
        open_at(Page::Files),
        |_, _| {},
    );
}
