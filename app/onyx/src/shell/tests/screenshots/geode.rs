//! Pictures of a folder in Geode: the start page, a text beside the tree, and the
//! button that leads there.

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
