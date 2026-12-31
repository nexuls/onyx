//! Pictures of the trash, and of pinned folders beside it.

use super::super::super::dialog::Content;
use super::super::trash::throw_away;
use super::*;

fn is_listed(shell: &Shell, cx: &App) -> bool {
    match shell.content() {
        Some(Content::Trash(view)) => view.read(cx).is_ready(),
        Some(
            Content::Settings(_)
            | Content::Apps(_)
            | Content::QuickPreview(..)
            | Content::Closing(_)
            | Content::Trust(_)
            | Content::Doubt(_)
            | Content::Unlock(_)
            | Content::Archive(_)
            | Content::Compress(_)
            | Content::Properties(_),
        )
        | None => false,
    }
}

fn save_trash(
    name: &str,
    size: Size<Pixels>,
    look: Appearance,
    tree: &Tree,
    keys: &[&'static str],
) {
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        for name in ["Projects", "Music"] {
            let folder = AbsPath::parse(tree.at(name)).unwrap();
            shell
                .places
                .update(cx, |places, cx| places.toggle_pin(&folder, cx));
        }
        shell.home = Some(tree.path());
        shell.open_trash(window, cx);
    };
    save_when(
        name,
        size,
        look,
        &tree.path(),
        prepare,
        is_listed,
        |window, cx| {
            bind_keys(cx);
            for key in keys {
                window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                window.draw(cx).clear(cx);
            }
        },
    );
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_trash() {
    let usual = size(px(1200.0), px(720.0));
    let tree = Tree::new(FILES);
    tree.write("Projects/old/sketch.png", "x");
    save_trash("trash-empty", usual, Appearance::Light, &tree, &[]);
    throw_away(
        &tree,
        &[
            "Archive.zip",
            "holiday-2.jpg",
            "main.rs",
            "Projects/old/sketch.png",
            "Documents",
            "song.flac",
        ],
    );
    let chosen = ["down", "down", "shift-down"];
    save_trash("trash-light", usual, Appearance::Light, &tree, &chosen);
    save_trash("trash-dark", usual, Appearance::Dark, &tree, &chosen);
    let erase = ["ctrl-a", "delete"];
    save_trash("trash-erase", usual, Appearance::Dark, &tree, &erase);
    let narrow = size(px(520.0), px(480.0));
    save_trash("trash-narrow", narrow, Appearance::Light, &tree, &chosen);
}
