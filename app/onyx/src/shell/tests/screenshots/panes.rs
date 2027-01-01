//! Pictures of the window with several panes, as cards and from edge to edge.

use onyx_theme::Panes;

use super::*;

fn save_joined(
    name: &str,
    look: Appearance,
    folder: &AbsPath,
    in_geode: bool,
    panes: usize,
    sidebar: bool,
) {
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        onyx_ui::set_panes(Panes::Joined, cx);
        if in_geode {
            shell.enter_geode(folder, window, cx);
            let file = AbsPath::parse(folder.as_path().join("src/main.rs")).unwrap();
            let files = shell.files.clone();
            files.update(cx, |files, cx| files.edit(file, window, cx));
        }
        for side in [Side::Right, Side::Bottom].into_iter().take(panes - 1) {
            let files = shell.files.clone();
            files.update(cx, |files, cx| files.split(side, window, cx));
        }
        if !sidebar {
            shell.change_sidebar(cx, onyx_workbench::Sidebar::toggle);
        }
    };
    let ready = |shell: &Shell, cx: &App| {
        let tree = shell.geode.as_ref().map(|geode| geode.tree.read(cx));
        let tab = shell.files.read(cx).current(cx).read(cx);
        let editor = tab.editor().map(|editor| editor.read(cx));
        tree.is_none_or(|tree| tree.is_settled() && tree.is_versioned())
            && editor.is_none_or(EditorView::is_settled)
    };
    let usual = size(px(1100.0), px(700.0));
    let still = |_: &mut Window, cx: &mut App| cx.set_reduce_motion(true);
    save_when(name, usual, look, folder, prepare, ready, still);
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_panes_from_edge_to_edge() {
    let repo = onyx_testkit::Repo::new();
    repo.write(".gitignore", "target/\n*.log\n");
    repo.write("src/main.rs", super::editing::CODE);
    repo.write("target/debug/onyx", "");
    repo.write(".github/ci.yml", "");
    repo.write("build.log", "");
    repo.write("README.md", "# Words");
    let (light, dark) = (Appearance::Light, Appearance::Dark);
    let tree = Tree::new(FILES);
    save_joined("joined-explorer", dark, &tree.path(), false, 1, true);
    save_joined("joined-panes", light, &tree.path(), false, 3, true);
    save_joined("joined-closed", dark, &tree.path(), false, 1, false);
    save_joined("joined-geode-dark", dark, &repo.path(), true, 1, true);
    save_joined("joined-geode-light", light, &repo.path(), true, 2, true);
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_panes() {
    let tree = Tree::new(FILES);
    super::save("panes-dark", Appearance::Dark, &tree.path(), three_panes);
    super::save("panes-light", Appearance::Light, &tree.path(), three_panes);
}
