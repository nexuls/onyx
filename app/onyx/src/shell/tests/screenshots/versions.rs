//! Pictures of a folder with changed files, in every place that marks them.

use onyx_testkit::Repo;

use super::*;

/// A merge that stopped, with one file of every kind.
fn repo() -> Repo {
    let repo = Repo::new();
    for name in ["docs/guide.md", "src/lib.rs", "main.rs", "old name.md"] {
        repo.write(name, &format!("some lines\nof {name}\n"));
    }
    repo.write("Cargo.toml", "one\n");
    repo.commit("First");
    repo.git(&["switch", "--quiet", "--create", "feat/marks"]);
    repo.write("Cargo.toml", "two\n");
    repo.commit("Ours");
    repo.git(&["branch", "--quiet", "--set-upstream-to=main"]);
    repo.git(&["switch", "--quiet", "main"]);
    repo.write("Cargo.toml", "six\n");
    repo.commit("Theirs");
    repo.git(&["switch", "--quiet", "feat/marks"]);
    assert!(!repo.try_git(&["merge", "main"]).status.success());
    repo.git(&["mv", "old name.md", "new name.md"]);
    repo.write("added.rs", "");
    repo.git(&["add", "added.rs"]);
    repo.write("src/lib.rs", "other\n");
    repo.write("main.rs", "other\n");
    repo.write("notes/idea.txt", "");
    repo.write(
        "A very long name of a new file that has to be shortened.md",
        "",
    );
    repo
}

fn save(
    name: &str,
    look: Appearance,
    prepare: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>),
) {
    let repo = repo();
    let ready = |shell: &Shell, cx: &App| {
        let files = shell.files.read(cx);
        let branch = files.view(cx).map(|view| view.read(cx).is_versioned());
        let tree = shell.geode.as_ref().map(|geode| geode.tree.read(cx));
        branch.unwrap_or(true) && tree.is_none_or(|tree| tree.is_versioned() && tree.is_settled())
    };
    let usual = size(px(1100.0), px(560.0));
    save_when(name, usual, look, &repo.path(), prepare, ready, |_, _| {});
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_marks_in_lists() {
    save("git-list-dark", Appearance::Dark, |_, _, _| {});
    save("git-grid-light", Appearance::Light, |shell, _, cx| {
        let view = shell.files.read(cx).view(cx).unwrap().clone();
        view.update(cx, BrowseView::show_grid);
    });
    save("git-panes-dark", Appearance::Dark, |shell, window, cx| {
        shell.with_files(window, cx, |files, window, cx| {
            files.split(Side::Right, window, cx);
            files.split(Side::Right, window, cx);
        });
    });
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_marks_in_the_tree() {
    for (name, look) in [
        ("git-tree-dark", Appearance::Dark),
        ("git-tree-light", Appearance::Light),
    ] {
        save(name, look, |shell, window, cx| {
            let folder = shell.files.read(cx).folder(cx);
            shell.enter_geode(&folder, window, cx);
        });
    }
}
