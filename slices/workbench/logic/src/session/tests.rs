//! Tests of what the next start brings back.

use super::*;
use crate::Side;

fn path(name: &str) -> AbsPath {
    AbsPath::parse(std::env::temp_dir().join(name)).unwrap()
}

/// `a` and `b` in tabs at the left, `c` over `d` at the right, `c` focused.
fn session() -> Session {
    let mut folders = Workspace::new(path("a"));
    folders.focused_mut().tabs.open(path("b"));
    let left = folders.focused().id();
    folders.split(left, Side::Right, path("c"));
    let right = folders.focused().id();
    folders.split(right, Side::Bottom, path("d"));
    let split = folders.layout().dividers()[0].split;
    folders.set_share(split, Share::new(0.3));
    folders.focus(right);
    Session {
        folders: Some(folders),
        window: Some(WindowSize::new(900.4, 700.0, true)),
    }
}

/// The folders of each pane in reading order, `*` before those on screen, and
/// where the pane lies.
fn describe(folders: &Workspace<AbsPath>) -> Vec<(String, crate::Area)> {
    let placements = folders.layout().placements().into_iter();
    let panes = placements.map(|placement| {
        let tabs = &folders.pane(placement.pane).unwrap().tabs;
        let names = tabs.iter().map(|folder| {
            let mark = if folder == tabs.current() { "*" } else { "" };
            format!("{mark}{}", folder.name().unwrap().display())
        });
        (names.collect::<Vec<_>>().join(" "), placement.area)
    });
    panes.collect()
}

#[test]
fn a_session_comes_back_as_it_was() {
    let before = session();
    let (after, understood) = Session::parse(&before.to_text());
    assert!(understood);
    assert_eq!(after.window, before.window);
    let (before, after) = (before.folders.unwrap(), after.folders.unwrap());
    assert_eq!(describe(&after), describe(&before));
    assert_eq!(describe(&after)[0].0, "a *b");
    assert_eq!(*after.focused().tabs.current(), path("c"));
    // Written again, nothing changes any more.
    let again = Session {
        folders: Some(after.clone()),
        window: None,
    };
    assert_eq!(Session::parse(&again.to_text()), (again, true));
}

#[test]
fn a_restored_session_can_be_worked_with() {
    let (session, _) = Session::parse(&session().to_text());
    let mut folders = session.folders.unwrap();
    let ids: std::collections::HashSet<_> = folders
        .layout()
        .dividers()
        .iter()
        .map(|divider| divider.split)
        .collect();
    assert_eq!(ids.len(), 2);
    folders.split(folders.focused().id(), Side::Left, path("new"));
    let dividers = folders.layout().dividers();
    assert!(dividers.iter().any(|divider| !ids.contains(&divider.split)));
    while let crate::Closing::Closed(_) = folders.close(folders.current()) {}
    assert_eq!(folders.count(), 1);
}

#[test]
fn what_makes_no_sense_is_left_out() {
    let mut json: Value = serde_json::from_str(&session().to_text()).unwrap();
    // The upper pane at the right loses its only tab, and the lower one all.
    json["panes"]["second"]["first"]["tabs"] = json!(["not a path"]);
    json["window"]["width"] = json!("wide");
    let (session, understood) = Session::parse(&json.to_string());
    assert!(!understood);
    assert_eq!(session.window, None);
    let names: Vec<_> = describe(&session.folders.unwrap())
        .into_iter()
        .map(|(names, _)| names)
        .collect();
    assert_eq!(names, ["a *b", "*d"]);
    for text in ["", "{", "[]", r#"{"version": 1, "panes": {"tabs": []}}"#] {
        assert_eq!(Session::parse(text).0, Session::default(), "{text}");
    }
}

#[test]
fn windows_keep_a_useful_size() {
    assert_eq!(WindowSize::new(1.0, 1e9, false).size(), (480.0, 16_000.0));
}
