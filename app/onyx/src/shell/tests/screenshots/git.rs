//! Pictures of repositories, commits and changes, in the explorer and in Geode.

use onyx_git::{Area, CommitId, RepoPath};
use onyx_testkit::Repo;

use super::*;
use crate::tab::TabView;

const BEFORE: &str = "//! Sums.\n\n/// Adds two numbers.\npub fn add(a: u32, b: u32) -> u32 {\n    a + b\n}\n\npub fn name() -> &'static str {\n    \"sums\"\n}\n";

/// Two merged branches, one that is not, and changes of every kind.
fn repo() -> Repo {
    let repo = Repo::new();
    let commit = |file: &str, text: &str, subject: &str| {
        repo.write(file, text);
        repo.commit(subject);
    };
    commit("src/lib.rs", BEFORE, "Add up numbers");
    commit("README.md", "# Sums\n\nAdds.\n", "Say what this is for");
    for (branch, file) in [("feat/product", "src/mul.rs"), ("fix/words", "words.md")] {
        repo.git(&["switch", "--quiet", "--create", branch]);
        commit(file, "one\n", &format!("Begin with {file}"));
        commit(file, "one\ntwo\n", &format!("Go on with {file}"));
        repo.git(&["switch", "--quiet", "main"]);
        commit(
            "notes.md",
            &format!("{branch}\n"),
            "Write down what comes next",
        );
        repo.git(&["merge", "--quiet", "--no-edit", branch]);
    }
    repo.git(&["tag", "v0.1.0"]);
    repo.git(&["switch", "--quiet", "--create", "feat/other"]);
    commit("other.md", "one\n", "Try something else");
    repo.git(&["switch", "--quiet", "main"]);
    let after = BEFORE
        .replace("u32", "u64")
        .replace("\"sums\"", "\"totals\"");
    repo.write("src/lib.rs", &after);
    repo.write("src/div.rs", "pub fn divide() {}\n");
    repo.rename("README.md", "ABOUT.md");
    repo.git(&["add", "--all"]);
    repo.commit("Count further than four billion");
    repo.write("src/lib.rs", &after.replace("Adds two", "Adds up two"));
    repo.git(&["add", "src/lib.rs"]);
    repo.write("notes.md", "Divide.\nMultiply.\n");
    repo.write("ideas.txt", "Roots\n");
    repo
}

/// What is shown, once everything of it is read.
fn is_ready(shell: &Shell, cx: &App) -> bool {
    let tab = shell.files.read(cx).current(cx).read(cx);
    let sidebar = shell.geode.as_ref();
    let shown = match tab {
        TabView::Repository(view) => view.read(cx).is_settled(cx),
        TabView::Changes(view) => view.read(cx).is_settled(cx),
        TabView::Folder(_) | TabView::File { .. } | TabView::Terminal(_) | TabView::Start(_) => {
            true
        }
    };
    shown && sidebar.is_none_or(|geode| geode.repository.read(cx).is_settled(cx))
}

fn save(
    name: &str,
    look: Appearance,
    prepare: impl FnOnce(&mut Shell, &AbsPath, &CommitId, &mut Window, &mut Context<Shell>),
) {
    let repo = repo();
    let id = CommitId::parse(repo.git(&["rev-parse", "HEAD"]).trim_ascii()).unwrap();
    let usual = size(px(1200.0), px(760.0));
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        prepare(shell, &repo.path(), &id, window, cx);
    };
    save_when(
        name,
        usual,
        look,
        &repo.path(),
        prepare,
        is_ready,
        |_, _| {},
    );
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_a_repository() {
    for (name, look) in [
        ("git-history-dark", Appearance::Dark),
        ("git-history-light", Appearance::Light),
    ] {
        save(name, look, |shell, _, _, window, cx| {
            shell.with_files(window, cx, Files::open_repository);
        });
    }
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_a_commit_in_one_page() {
    for (name, look) in [
        ("git-commit-dark", Appearance::Dark),
        ("git-commit-light", Appearance::Light),
    ] {
        save(name, look, |shell, root, id, window, cx| {
            shell.with_files(window, cx, |files, window, cx| {
                files.open_commit(root.clone(), id, window, cx);
            });
        });
    }
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_git_in_geode() {
    for (name, look) in [
        ("git-geode-dark", Appearance::Dark),
        ("git-geode-light", Appearance::Light),
    ] {
        save(name, look, |shell, root, id, window, cx| {
            shell.enter_geode(root, window, cx);
            shell.open_repository(window, cx);
            shell.with_files(window, cx, |files, window, cx| {
                files.open_commit(root.clone(), id, window, cx);
            });
        });
    }
    save(
        "git-geode-changes",
        Appearance::Dark,
        |shell, root, _, window, cx| {
            shell.enter_geode(root, window, cx);
            shell.open_repository(window, cx);
            shell.with_files(window, cx, |files, window, cx| {
                let path = RepoPath::parse("notes.md").unwrap();
                files.open_changes(root.clone(), Area::Files, path, window, cx);
            });
        },
    );
}
