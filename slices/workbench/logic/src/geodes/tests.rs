//! Tests of what is remembered of the folders in Geode.

use onyx_fs::Stored as _;

use super::*;
use crate::Session;

fn path(name: &str) -> AbsPath {
    AbsPath::parse(std::env::temp_dir().join(name)).unwrap()
}

#[test]
fn a_folder_is_found_as_it_was_left() {
    let mut geodes = Geodes::default();
    let first = geodes.enter(&path("a")).clone();
    assert_eq!(
        *first.tabs.focused().tabs.current(),
        TabContent::Start(path("a"))
    );
    let open = geodes.open_mut(&path("a")).unwrap();
    open.tabs
        .focused_mut()
        .tabs
        .open(TabContent::File(path("a/b")));
    open.unfolded.push(path("a/c"));
    open.side = SidePart::History;
    let changed = open.clone();
    geodes.enter(&path("other"));
    geodes.close(&path("a"));

    // It also survives until the next start.
    let session = Session {
        geodes,
        ..Session::default()
    };
    let (read, understood) = Session::parse(&session.to_text());
    assert!(understood);
    assert_eq!(read, session);
    let mut geodes = read.geodes;
    assert_eq!(geodes.shown().unwrap().folder, path("other"));
    assert_eq!(*geodes.enter(&path("a")), changed);
    geodes.close(&path("a"));
    for number in 0..MOST {
        let folder = path(&number.to_string());
        geodes.enter(&folder);
        geodes.close(&folder);
    }
    assert_eq!(*geodes.enter(&path("a")), first, "forgotten");
}

#[test]
fn a_closed_folder_can_be_forgotten() {
    let mut geodes = Geodes::default();
    for name in ["a", "b", "c", "open"] {
        geodes.enter(&path(name));
    }
    for name in ["a", "b", "c"] {
        geodes.close(&path(name));
    }
    let left = |geodes: &Geodes| -> Vec<_> {
        let left = geodes.left().iter();
        left.map(|geode| geode.folder.clone()).collect()
    };
    geodes.forget(&path("b"));
    // One that is open is not closed by this.
    geodes.forget(&path("open"));
    assert_eq!(left(&geodes), [path("c"), path("a")]);
    geodes.forget_left();
    assert_eq!(left(&geodes), []);
    assert_eq!(geodes.shown().unwrap().folder, path("open"));
}

#[test]
fn several_are_open_and_the_neighbour_follows() {
    let mut geodes = Geodes::default();
    assert_eq!(geodes.beside(true), None);
    for name in ["a", "b", "c"] {
        geodes.enter(&path(name));
    }
    let shown = |geodes: &Geodes| geodes.shown().map(|geode| geode.folder.clone());
    let beside = |geodes: &Geodes, forward| geodes.beside(forward).unwrap().folder.clone();
    assert_eq!(beside(&geodes, true), path("a"));
    assert_eq!(beside(&geodes, false), path("b"));
    geodes.enter(&path("b"));
    assert_eq!(geodes.open().len(), 3);
    geodes.close(&path("a"));
    assert_eq!(shown(&geodes), Some(path("b")));
    geodes.close(&path("b"));
    assert_eq!(shown(&geodes), Some(path("c")));
    geodes.hide();
    assert_eq!(shown(&geodes), None);
    assert_eq!(geodes.last().unwrap().folder, path("c"));
    geodes.enter(&path("c"));
    geodes.close(&path("c"));
    assert_eq!((shown(&geodes), geodes.last()), (None, None));
}

#[test]
fn what_makes_no_sense_is_left_out() {
    let text = json!({
        "version": 1,
        "geode": { "open": [{ "folder": 1 }], "current": 7, "shown": true },
        "geodes": [{ "folder": "not a path" }, { "folder": path_to_text(&path("a")) }],
    });
    let (session, understood) = Session::parse(&text.to_string());
    assert!(!understood);
    assert_eq!(session.geodes.shown(), None);
    assert_eq!(session.geodes.left(), [Geode::new(path("a"))]);
}
