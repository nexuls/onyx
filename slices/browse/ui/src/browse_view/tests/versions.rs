//! Tests of what is told about single files: by version control, and by the player.

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use onyx_core::{Mark, MarkedPaths, Marks, SeenPart};

use super::*;

fn marks(folder: &AbsPath) -> Marks {
    let changes = [("b", Mark::Changed), ("docs/new", Mark::New)];
    let changes = changes.map(|(path, mark)| (Path::new(path), Some(mark)));
    Marks::new(MarkedPaths::new(changes).into(), folder.clone(), "".into())
}

fn set(screen: &mut Screen, marks: Option<Marks>) {
    let view = screen.view.clone();
    screen
        .cx
        .update(|cx| view.update(cx, |view, cx| view.set_marks(marks, cx)));
    screen.cx.run_until_parked();
}

#[gpui_kit::test]
async fn marks_are_told_in_every_arrangement(cx: &mut TestAppContext) {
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
        set(&mut screen, Some(marks(&tree.path())));
        let wanted = [Some("contains changes"), None, Some("changed")];
        let wanted = wanted.map(|words| words.map(str::to_owned));
        assert_eq!(descriptions(&mut screen), wanted);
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

#[gpui_kit::test]
async fn begun_films_say_how_far_they_were_seen(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.mkv = 1", "b.mkv = 1", "c.mp3 = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a.mkv", "b.mkv", "c.mp3"]);
    let half = SeenPart::new(Duration::from_secs(50), Duration::from_secs(100)).unwrap();
    let begun = ["a.mkv", "c.mp3"].map(|name| (AbsPath::parse(tree.at(name)).unwrap(), half));
    let view = screen.view.clone();
    let begun = Rc::new(begun.into_iter().collect());
    let set = |cx: &mut gpui_kit::App| view.update(cx, |view, cx| view.set_begun(begun, cx));
    screen.cx.update(set);
    for keys in ["alt-1", "alt-2"] {
        screen.keys(keys);
        screen.cx.run_until_parked();
        let read = screen.cx.update_window(screen.window, |_, window, _| {
            ["a.mkv", "b.mkv", "c.mp3"]
                .map(|name| window.find_by_label(name).description().map(str::to_owned))
        });
        // Songs go on as well, but nobody has to finish them.
        assert_eq!(read.unwrap(), [Some("seen to 50 %".to_owned()), None, None]);
    }
}
