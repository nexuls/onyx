//! Pictures of the quick preview, and of a tab with a picture. Real pictures are missing,
//! since only the app itself can start the program that reads them.

use super::super::super::dialog::Content;
use super::*;

/// Opens the card for this file.
fn save_card(name: &str, width: f32, look: Appearance, tree: &Tree, chosen: &str) {
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        let view = shell.files.read(cx).view(cx).unwrap().clone();
        // The rows are needed for it, and come later.
        let names = [EntryName::parse(chosen).unwrap()];
        view.update(cx, |view, cx| view.choose(names, cx));
        cx.spawn_in(window, async move |shell, cx| {
            let mut is_open = false;
            while !is_open {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(5))
                    .await;
                is_open = shell
                    .update_in(cx, |shell, window, cx| {
                        shell.show_quick_preview(window, cx);
                        shell.content().is_some()
                    })
                    .unwrap_or(true);
            }
        })
        .detach();
    };
    let ready = |shell: &Shell, cx: &App| match shell.content() {
        Some(Content::QuickPreview(_, reader)) => reader.read(cx).is_settled(cx),
        _ => false,
    };
    let window = size(px(width), px(720.0));
    save_when(name, window, look, &tree.path(), prepare, ready, |_, _| {});
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_quick_preview() {
    let tree = Tree::new(FILES);
    let lines = "Black, with bands of white, cut from the side of a hill.\n";
    tree.write("notes.md", &lines.repeat(60));
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    save_card("quick-text", 1200.0, light, &tree, "notes.md");
    tree.write("page.md", super::aside::PAGE);
    tree.write("main.rs", super::editing::CODE);
    save_card("quick-page", 1200.0, dark, &tree, "page.md");
    save_card("quick-code", 1200.0, light, &tree, "main.rs");
    save_card("quick-none", 1200.0, dark, &tree, "Archive.zip");
    let long = FILES[11].split(" = ").next().unwrap();
    save_card("quick-narrow", 560.0, light, &tree, long);
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_a_tab_with_a_picture() {
    let tree = Tree::new(FILES);
    // What a file is depends on its first bytes.
    for name in ["holiday-2.jpg", "holiday-10.jpg"] {
        tree.write(name, "GIF89a");
    }
    let path = AbsPath::parse(tree.at("holiday-2.jpg")).unwrap();
    let open = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        shell.with_files(window, cx, |files, window, cx| {
            files.open_file(path.clone(), window, cx);
        });
    };
    let ready = |shell: &Shell, cx: &App| {
        let tab = shell.files.read(cx).current(cx).read(cx);
        tab.viewer()
            .is_some_and(|viewer| viewer.read(cx).is_settled(cx))
    };
    for (name, look) in [
        ("viewer-dark", Appearance::Dark),
        ("viewer-light", Appearance::Light),
    ] {
        let window = size(px(1200.0), px(720.0));
        save_when(name, window, look, &tree.path(), open, ready, |_, _| {});
    }
    onyx_preview::testing::read_here();
    tree.write("paper.pdf", &onyx_preview::testing::pdf(12));
    let path = AbsPath::parse(tree.at("paper.pdf")).unwrap();
    let open = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        shell.with_files(window, cx, |files, window, cx| {
            files.open_file(path.clone(), window, cx);
        });
    };
    for (name, look) in [
        ("document-dark", Appearance::Dark),
        ("document-light", Appearance::Light),
    ] {
        let window = size(px(1200.0), px(720.0));
        save_when(name, window, look, &tree.path(), open, ready, |_, _| {});
    }
}
