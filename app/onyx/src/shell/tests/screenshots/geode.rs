//! Pictures of a folder in Geode: the start page, a text beside the tree, and the
//! button that leads there.

use gpui_kit::Modifiers;
use gpui_kit::{MouseButton, MouseDownEvent, PlatformInput};

use super::*;

/// The tree is read by another thread.
fn is_read(shell: &Shell, cx: &App) -> bool {
    let tree = shell.geode.as_ref().map(|geode| geode.tree.read(cx));
    let tab = shell.files.read(cx).current(cx).read(cx);
    let editor = tab.editor().map(|editor| editor.read(cx));
    tree.is_some_and(|tree| tree.is_settled() && tree.unfolded().len() < 9)
        && editor.is_none_or(EditorView::is_settled)
}

fn save(name: &str, look: Appearance, file: Option<&str>, tree: &Tree, typed: &[&'static str]) {
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        for folder in ["docs", "website"] {
            let folder = AbsPath::parse(tree.at(folder)).unwrap();
            shell.enter_geode(&folder, window, cx);
        }
        shell.enter_geode(&tree.path(), window, cx);
        if let Some(file) = file {
            let file = AbsPath::parse(tree.at(file)).unwrap();
            shell
                .files
                .update(cx, |files, cx| files.edit(file, window, cx));
            // One more, for a moment.
            let words = AbsPath::parse(tree.at("README.md")).unwrap();
            if typed.is_empty() {
                shell
                    .files
                    .update(cx, |files, cx| files.peek(words, window, cx));
            }
        }
    };
    let act = |window: &mut Window, cx: &mut App| {
        bind_keys(cx);
        for key in typed {
            window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            window.draw(cx).clear(cx);
        }
    };
    let usual = size(px(1100.0), px(700.0));
    save_when(name, usual, look, &tree.path(), prepare, is_read, act);
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_geode() {
    let tree = Tree::new(&[
        ".git/",
        "assets/",
        "docs/",
        "website/",
        "src/",
        "src/parser/",
        "src/parser/lines.rs = //! Lines.",
        "src/lib.rs = //! The library.",
        "tests/",
        "Cargo.toml = [package]",
        "README.md = # Words",
        "logo.png = PNG",
    ]);
    tree.write("src/main.rs", super::editing::CODE);
    let (light, dark) = (Appearance::Light, Appearance::Dark);
    let file = Some("src/main.rs");
    save("geode-start-light", light, None, &tree, &["down"]);
    save("geode-start-dark", dark, None, &tree, &[]);
    save("geode-light", light, file, &tree, &[]);
    save("geode-dark", dark, file, &tree, &["x"]);
    save("geode-name", dark, file, &tree, &["shift-f9", "f2"]);
}

/// With the menu of the folders, and with the switch alone in the explorer.
#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_open_folders() {
    let folders: Vec<_> = (1..9).map(|at| format!("part-{at}/")).collect();
    let mut folders: Vec<_> = folders.iter().map(String::as_str).collect();
    folders.extend(["a folder with quite a long name/", "app/src/", "lib/src/"]);
    let tree = Tree::new(&folders);
    let long = "a folder with quite a long name";
    let few = ["app/src", "lib/src", long];
    let many = ["part-1", "part-2", "part-3", "part-4", "part-5", "part-6"];
    let many = [&many[..], &[long, "part-7"]].concat();
    let usual = size(px(1100.0), px(700.0));
    for (name, look, open, back) in [
        ("geodes-light", Appearance::Light, &few[..], false),
        ("geodes-dark", Appearance::Dark, &few[..], false),
        ("geodes-explorer", Appearance::Light, &few[..], true),
        ("geodes-many", Appearance::Dark, &many[..], false),
    ] {
        let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
            for folder in open {
                let folder = AbsPath::parse(tree.at(folder)).unwrap();
                shell.enter_geode(&folder, window, cx);
            }
            if open.len() > few.len() {
                let folder = AbsPath::parse(tree.at(long)).unwrap();
                shell.drop_geode(&folder, window, cx);
            }
            if back {
                shell.show_explorer(window, cx);
            }
        };
        let act = |window: &mut Window, cx: &mut App| {
            cx.set_reduce_motion(true);
            window.draw(cx).clear(cx);
            if back {
                return;
            }
            let label = format!("Folder in Geode: {}", name_of(open[open.len() - 1]));
            let position = window.find_by_label(&label).bounds().center();
            let press = MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            };
            window.dispatch_event(PlatformInput::MouseDown(press), cx);
            for _ in 0..3 {
                window.draw(cx).clear(cx);
            }
        };
        let ready = |shell: &Shell, cx: &App| back || is_read(shell, cx);
        save_when(name, usual, look, &tree.path(), prepare, ready, act);
    }
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
