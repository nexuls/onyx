//! Pictures of repositories, commits and changes, in the explorer and in Geode.

use gpui_kit::{MouseMoveEvent, PlatformInput, point};
use onyx_git::{Area, CommitId, RepoPath};
use onyx_git_ui::{Choice, Part, RepositoryEvent, Subject};
use onyx_testkit::Repo;
use onyx_workbench::SidePart;

use super::dragging::hold;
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
    repo.write("ideas/roots.txt", "Roots\n");
    repo.write("ideas/later/powers.txt", "Powers\n");
    repo.write("ideas/what-to-do-about-very-long-names.txt", "Cut\n");
    repo
}

/// What is shown, once everything of it is read.
fn is_ready(shell: &Shell, cx: &App) -> bool {
    let tab = shell.files.read(cx).current(cx).read(cx);
    let sidebar = shell.geode.as_ref();
    let shown = match tab {
        TabView::Repository(view) => view.read(cx).is_settled(cx),
        TabView::Changes { view, .. } => view.read(cx).is_settled(cx),
        TabView::Insight(view) => view.read(cx).is_settled(cx),
        TabView::History(view) => view.read(cx).is_settled(cx),
        TabView::Folder(_)
        | TabView::File { .. }
        | TabView::Viewer { .. }
        | TabView::Archive { .. }
        | TabView::Web { .. }
        | TabView::Player { .. }
        | TabView::Terminal(_)
        | TabView::Usage { .. }
        | TabView::Start(_)
        | TabView::Visit(_) => true,
    };
    shown && sidebar.is_none_or(|geode| geode.repository.read(cx).is_settled(cx))
}

fn save(
    name: &str,
    look: Appearance,
    prepare: impl FnOnce(&mut Shell, &AbsPath, &CommitId, &mut Window, &mut Context<Shell>),
) {
    save_after(name, look, prepare, |_, _| {});
}

/// The same, after the user did something.
fn save_after(
    name: &str,
    look: Appearance,
    prepare: impl FnOnce(&mut Shell, &AbsPath, &CommitId, &mut Window, &mut Context<Shell>),
    act: impl FnOnce(&mut Window, &mut App),
) {
    let repo = repo();
    let id = CommitId::parse(repo.git(&["rev-parse", "HEAD"]).trim_ascii()).unwrap();
    let usual = size(px(1200.0), px(760.0));
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        prepare(shell, &repo.path(), &id, window, cx);
    };
    save_when(name, usual, look, &repo.path(), prepare, is_ready, act);
}

/// Shows a part of the repository in the explorer.
fn show(
    part: Part,
) -> impl FnOnce(&mut Shell, &AbsPath, &CommitId, &mut Window, &mut Context<Shell>) {
    move |shell, _, _, window, cx| {
        shell.with_files(window, cx, Files::open_repository);
        if let TabView::Repository(page) = shell.files.read(cx).current(cx).read(cx) {
            let page = page.clone();
            page.update(cx, |page, cx| page.show(part, window, cx));
        }
    }
}

fn choose(
    shell: &Shell,
    root: &AbsPath,
    event: &RepositoryEvent,
    window: &mut Window,
    cx: &mut Context<Shell>,
) {
    shell.files.update(cx, |files, cx| {
        files.follow_repository(root.clone(), event, window, cx);
    });
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_a_repository() {
    save("git-history-dark", Appearance::Dark, show(Part::History));
    save("git-changes-dark", Appearance::Dark, show(Part::Changes));
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_light_screenshots_of_a_repository() {
    save("git-history-light", Appearance::Light, show(Part::History));
    save("git-changes-light", Appearance::Light, show(Part::Changes));
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_a_commit_in_one_page() {
    for (name, look) in [
        ("git-commit-dark", Appearance::Dark),
        ("git-commit-light", Appearance::Light),
    ] {
        save(name, look, |shell, root, id, window, cx| {
            let event = RepositoryEvent::Commit(id.clone(), Choice::Opened);
            choose(shell, root, &event, window, cx);
        });
    }
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_the_history_of_a_folder() {
    for (name, look) in [
        ("git-path-history-dark", Appearance::Dark),
        ("git-path-history-light", Appearance::Light),
    ] {
        save(name, look, |shell, root, _, window, cx| {
            let src = EntryName::parse("src").unwrap();
            let subject = Subject::Folder(root.join(&src));
            shell.with_files(window, cx, |files, window, cx| {
                files.open_history(subject, window, cx);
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
            shell.show_side(SidePart::History, window, cx);
            let event = RepositoryEvent::Commit(id.clone(), Choice::Pressed);
            choose(shell, root, &event, window, cx);
        });
    }
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_changes_in_geode() {
    for (name, look) in [
        ("git-geode-changes-dark", Appearance::Dark),
        ("git-geode-changes-light", Appearance::Light),
    ] {
        save(name, look, |shell, root, _, window, cx| {
            shell.enter_geode(root, window, cx);
            shell.show_side(SidePart::Changes, window, cx);
            let path = RepoPath::parse("notes.md").unwrap();
            let event = RepositoryEvent::Change(Area::Files, path, Choice::Pressed);
            choose(shell, root, &event, window, cx);
        });
    }
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_chosen_lines() {
    for (name, look) in [
        ("git-lines-dark", Appearance::Dark),
        ("git-lines-light", Appearance::Light),
    ] {
        // Over the old version of a line and the new one.
        save_after(name, look, show(Part::Changes), |window, cx| {
            let at = |y| point(px(800.0), px(y));
            hold(at(166.0), at(186.0), window, cx);
        });
    }
}

/// The buttons of a file stand over the end of its name, and only below the pointer.
#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_the_buttons_of_a_file() {
    for (name, look) in [
        ("git-file-buttons-dark", Appearance::Dark),
        ("git-file-buttons-light", Appearance::Light),
    ] {
        let prepare = |shell: &mut Shell,
                       root: &AbsPath,
                       _: &CommitId,
                       window: &mut Window,
                       cx: &mut Context<Shell>| {
            shell.enter_geode(root, window, cx);
            shell.show_side(SidePart::Changes, window, cx);
        };
        save_after(name, look, prepare, |window, cx| {
            // Above the file with the long name.
            let pointer = MouseMoveEvent {
                position: point(px(80.0), px(314.0)),
                ..MouseMoveEvent::default()
            };
            window.dispatch_event(PlatformInput::MouseMove(pointer), cx);
            window.draw(cx).clear(cx);
        });
    }
}
