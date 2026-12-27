//! Pictures of a tab with a picture. Real pictures are missing,
//! since only the app itself can start the program that reads them.

use super::*;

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
}
