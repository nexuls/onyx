//! Tests of what version control says about the files.

use std::path::Path;

use onyx_core::{Mark, MarkedPaths, Marks};

use super::*;

fn versions(folder: &AbsPath) -> Versions {
    let changes = [("b", Mark::Changed), ("docs/new", Mark::New)];
    let changes = changes.map(|(path, mark)| (Path::new(path), Some(mark)));
    Versions {
        marks: Marks::new(MarkedPaths::new(changes).into(), folder.clone(), "".into()),
        branch: "main ↑1".into(),
    }
}

fn set(screen: &mut Screen, versions: Option<Versions>) {
    let view = screen.view.clone();
    screen
        .cx
        .update(|cx| view.update(cx, |view, cx| view.set_versions(versions, cx)));
    screen.cx.run_until_parked();
}

#[gpui_kit::test]
async fn marks_and_the_branch_are_told_in_every_arrangement(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "a = 1", "b = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["docs", "a", "b"]);
    let descriptions = |screen: &mut Screen| {
        screen.cx.run_until_parked();
        let read = screen.cx.update_window(screen.window, |_, window, _| {
            ["docs", "a", "b"].map(|name| {
                let entry = window.find_by_label(name);
                entry.description().map(str::to_owned)
            })
        });
        read.unwrap()
    };
    for keys in ["alt-1", "alt-2"] {
        screen.keys(keys);
        assert_eq!(descriptions(&mut screen), [None, None, None]);
        let versions = versions(&tree.path());
        set(&mut screen, Some(versions));
        let wanted = [Some("contains changes"), None, Some("changed")];
        let wanted = wanted.map(|words| words.map(str::to_owned));
        assert_eq!(descriptions(&mut screen), wanted);
        let branch = screen.cx.update_window(screen.window, |_, window, _| {
            window.find_by_label("Branch").value().map(str::to_owned)
        });
        assert_eq!(branch.unwrap().as_deref(), Some("main ↑1"));
        set(&mut screen, None);
    }
}

#[gpui_kit::test]
async fn looking_again_is_told_to_the_app(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a"]);
    let events = screen.events();
    screen.keys("f5");
    assert_eq!(events.try_recv(), Ok(BrowseEvent::Refreshed));
}
