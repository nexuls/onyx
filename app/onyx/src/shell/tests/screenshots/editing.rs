//! Pictures of text files in tabs, and of the question before one is lost.

use super::*;

pub(super) const CODE: &str = r#"//! Counts the words of a text.

use std::collections::HashMap;

/// How often each word appears.
#[derive(Debug, Default)]
pub struct Count<'a> {
    words: HashMap<&'a str, usize>,
}

impl<'a> Count<'a> {
    pub fn of(text: &'a str) -> Self {
        let mut words = HashMap::new();
        for word in text.split_whitespace() {
            // The same word in other letters is another word.
            *words.entry(word).or_insert(0) += 1;
        }
        Self { words }
    }
}

fn main() {
    let count = Count::of("one two\tone");
    assert_eq!(count.words["one"], 2);
    println!("{count:?}");
}
"#;

/// The file is read by another thread.
fn is_read(shell: &Shell, cx: &App) -> bool {
    let tab = shell.files.read(cx).current(cx).read(cx);
    let editor = tab.editor().map(|editor| editor.read(cx));
    editor.is_some_and(EditorView::is_settled)
}

fn save(name: &str, look: Appearance, file: &str, tree: &Tree, typed: &[&'static str]) {
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        let file = AbsPath::parse(tree.at(file)).unwrap();
        shell
            .files
            .update(cx, |files, cx| files.edit(file, window, cx));
    };
    let act = |window: &mut Window, cx: &mut App| {
        bind_keys(cx);
        for key in typed {
            window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            window.draw(cx).clear(cx);
        }
    };
    let usual = size(px(1000.0), px(680.0));
    save_when(name, usual, look, &tree.path(), prepare, is_read, act);
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_texts() {
    let tree = Tree::new(FILES);
    tree.write("main.rs", CODE);
    tree.write("Archive.zip", "PK\0\0");
    save("text-light", Appearance::Light, "main.rs", &tree, &["down"]);
    let changed = ["down", "x", "ctrl-g", "1", "2"];
    save("text-dark", Appearance::Dark, "main.rs", &tree, &changed);
    let find = ["ctrl-h", "w", "o", "r", "d"];
    save("text-find", Appearance::Light, "main.rs", &tree, &find);
    tree.write("page.md", super::aside::PAGE);
    save(
        "text-page",
        Appearance::Light,
        "page.md",
        &tree,
        &["ctrl-shift-v"],
    );
    save("text-none", Appearance::Dark, "Archive.zip", &tree, &[]);
    for (name, look) in [
        ("text-closing-light", Appearance::Light),
        ("text-closing-dark", Appearance::Dark),
    ] {
        save(name, look, "main.rs", &tree, &["x", "ctrl-w"]);
    }
}
