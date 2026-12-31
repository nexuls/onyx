//! Pictures of the sidebar beside the files. Real pictures are missing, since only the
//! app itself can start the program that reads them.

use super::*;

/// A page with a bit of everything.
pub(super) const PAGE: &str = "# Stones

Black, with **bands of white**, cut from the _side of a hill_, and a line that is long. See [the list](#list).

![A hill](hill.png)

## List

- [x] wash
- [ ] sort

| Stone | Weight |
| --- | ---: |
| Onyx | 12 g |
| Opal | 3 g |

> It is only a stone.

```rust
fn main() { println!(\"stone\"); }
```
";

const POEM: &str = "# Stones\n\nBlack, with bands of white,\n\tcut from the side of a hill,\nand a line that goes on for much longer than there is room beside the files.\n";

fn tree() -> Tree {
    let tree = Tree::new(FILES);
    tree.write("notes.md", POEM);
    for name in ["a.jpg", "b.jpg", "c.mp3", "d.pdf", ".hidden"] {
        tree.write(&format!("Projects/{name}"), "1");
    }
    tree
}

/// Chooses these, which shows the preview.
pub(super) fn save_chosen(name: &str, width: f32, look: Appearance, tree: &Tree, chosen: &[&str]) {
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        let view = shell.files.read(cx).view(cx).unwrap().clone();
        let names = chosen.iter().map(|name| EntryName::parse(name).unwrap());
        view.update(cx, |view, cx| view.choose(names, cx));
        shell
            .files
            .update(cx, |files, cx| files.toggle_preview(window, cx));
    };
    let ready = |shell: &Shell, cx: &App| {
        let aside = shell.files.read(cx).aside(cx).unwrap().read(cx);
        aside.is_settled(cx)
    };
    let window = size(px(width), px(720.0));
    save_when(name, window, look, &tree.path(), prepare, ready, |_, _| {});
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_preview_of_a_file() {
    let tree = tree();
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    tree.write("notes.txt", POEM);
    save_chosen("aside-text", 1200.0, light, &tree, &["notes.txt"]);
    save_chosen("aside-file", 1200.0, dark, &tree, &["Archive.zip"]);
    tree.write("page.md", PAGE);
    tree.write("main.rs", super::editing::CODE);
    tree.write("data.bin", "\u{1}\u{2}Onyx\0 and other stones\0\0\u{7f}");
    save_chosen("aside-page-light", 1200.0, light, &tree, &["page.md"]);
    save_chosen("aside-page-dark", 1200.0, dark, &tree, &["page.md"]);
    save_chosen("aside-code-light", 1200.0, light, &tree, &["main.rs"]);
    save_chosen("aside-code-dark", 1200.0, dark, &tree, &["main.rs"]);
    save_chosen("aside-bytes", 1200.0, light, &tree, &["data.bin"]);
    // The files need the room.
    save_chosen("aside-no-room", 700.0, light, &tree, &["notes.md"]);
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_preview_of_folders() {
    let tree = tree();
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    save_chosen("aside-folder", 1200.0, light, &tree, &["Projects"]);
    save_chosen("aside-empty", 1200.0, dark, &tree, &["Music"]);
    let several = ["Projects", "notes.md", "song.flac"];
    save_chosen("aside-several", 1200.0, light, &tree, &several);
}
