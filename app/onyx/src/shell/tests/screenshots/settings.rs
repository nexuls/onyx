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
        ("settings-general", Page::General),
        ("settings-sidebar", Page::Sidebar),
        ("settings-editor", Page::Editor),
        ("settings-preview", Page::Preview),
        ("settings-advanced", Page::Advanced),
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
        ("settings-appearance-light", Page::Appearance),
        ("settings-operations", Page::Operations),
        ("settings-apps", Page::Apps),
        ("settings-terminal", Page::Terminal),
        ("settings-player", Page::Player),
        ("settings-git", Page::Git),
    ] {
        save(name, Appearance::Light, &tree.path(), open_at(page));
    }
    save_after(
        "settings-search",
        Appearance::Light,
        &tree.path(),
        open_at(Page::Appearance),
        |window, cx| {
            for key in ["t", "a", "b"] {
                window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                window.draw(cx).clear(cx);
            }
        },
    );
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshot_of_the_names_hidden_in_geode() {
    let tree = Tree::new(FILES);
    save_after(
        "settings-hidden-names",
        Appearance::Light,
        &tree.path(),
        open_at(Page::Files),
        |window, cx| {
            for key in ["g", "e", "o", "d", "e"] {
                window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                window.draw(cx).clear(cx);
            }
        },
    );
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_signals_in_the_settings() {
    let tree = Tree::new(FILES);
    for (name, look, width) in [
        ("settings-signals", Appearance::Dark, 1100.0),
        ("settings-signals-narrow", Appearance::Light, 520.0),
    ] {
        save_sized(
            name,
            size(px(width), px(640.0)),
            look,
            &tree.path(),
            open_at(Page::Preview),
            |window, cx| {
                for key in ["s", "i", "g", "n", "a", "l"] {
                    window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                    window.draw(cx).clear(cx);
                }
            },
        );
    }
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_buttons_in_the_settings() {
    let tree = Tree::new(FILES);
    for (name, look, width) in [
        ("settings-tools-dark", Appearance::Dark, 1200.0),
        ("settings-tools-light", Appearance::Light, 1200.0),
        ("settings-tools-narrow", Appearance::Dark, 520.0),
    ] {
        save_sized(
            name,
            size(px(width), px(900.0)),
            look,
            &tree.path(),
            |shell, window, cx| {
                // With the boxes of Geode as well.
                let same = look == Appearance::Dark;
                onyx_ui::change_settings::<onyx_settings::General>(cx, |it| it.same_tools = same);
                open_at(Page::Sidebar)(shell, window, cx);
            },
            |window, cx| {
                for key in ["t", "o", "o", "l", "b", "a", "r"] {
                    window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                    window.draw(cx).clear(cx);
                }
            },
        );
    }
}

/// A tall window, so that the themes below the lines are seen too.
#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_themes_on_offer() {
    let tree = Tree::new(FILES);
    for (name, look) in [
        ("settings-themes-dark", Appearance::Dark),
        ("settings-themes-light", Appearance::Light),
    ] {
        let tall = size(px(1100.0), px(1300.0));
        let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
            shell.appearance.update(cx, |model, cx| {
                model.change(cx, |looks| {
                    looks.brightness = match look {
                        Appearance::Light => onyx_appearance::Brightness::Light,
                        Appearance::Dark => onyx_appearance::Brightness::Dark,
                    };
                    looks.fonts.code = Some("JetBrainsMono Nerd Font Mono Medium".into());
                });
            });
            open_at(Page::Appearance)(shell, window, cx);
        };
        save_sized(name, tall, look, &tree.path(), prepare, |_, _| {});
    }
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

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_browser_in_the_settings() {
    use onyx_web::{Available, Choice, Settings};
    use onyx_web_ui::{Fetching, WebModel};
    let tree = Tree::new(FILES);
    let loading = Fetching::Loading(onyx_core::ByteSize::new(54_000_000));
    let chrome = onyx_platform::browsing::Browser::Chrome;
    for (name, look, width, browsers, fetching) in [
        (
            "settings-browser-dark",
            Appearance::Dark,
            1100.0,
            vec![chrome],
            Fetching::Nothing,
        ),
        (
            "settings-browser-light",
            Appearance::Light,
            1100.0,
            Vec::new(),
            loading,
        ),
        (
            "settings-browser-narrow",
            Appearance::Dark,
            520.0,
            Vec::new(),
            Fetching::Nothing,
        ),
    ] {
        save_sized(
            name,
            size(px(width), px(900.0)),
            look,
            &tree.path(),
            |shell, window, cx| {
                onyx_ui::change_settings::<Settings>(cx, |it| it.engine = Choice::WebKit);
                open_at(Page::Browser)(shell, window, cx);
            },
            |_, cx| {
                let here = Available {
                    webkit: true,
                    browsers,
                    downloaded: None,
                    can_download: true,
                };
                let model = WebModel::shared(cx);
                model.update(cx, |model, cx| model.pretend(here, fetching, cx));
            },
        );
    }
}
