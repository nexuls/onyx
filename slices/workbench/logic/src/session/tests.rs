//! Tests of what the next start brings back.

use onyx_core::AbsPath;

use super::*;
use crate::Side;

fn path(name: &str) -> AbsPath {
    AbsPath::parse(std::env::temp_dir().join(name)).unwrap()
}

fn folder(name: &str) -> TabContent {
    TabContent::Folder(path(name))
}

/// `a` and the file `b` in tabs at the left, `c` over a terminal in `d` at the
/// right, `c` focused.
fn session() -> Session {
    let mut folders = Workspace::new(folder("a"));
    folders.focused_mut().tabs.open(TabContent::File(path("b")));
    let left = folders.focused().id();
    folders.split(left, Side::Right, folder("c"));
    let right = folders.focused().id();
    folders.split(right, Side::Bottom, TabContent::Terminal(path("d")));
    let split = folders.layout().dividers()[0].split;
    folders.set_share(split, Share::new(0.3));
    folders.focus(right);
    Session {
        tabs: Some(folders),
        geodes: Geodes::default(),
        window: Some(WindowSize::new(900.4, 700.0, true)),
    }
}

/// The tabs of each pane in reading order, `*` before those on screen, and
/// where the pane lies.
fn describe(folders: &Workspace<TabContent>) -> Vec<(String, crate::Area)> {
    let placements = folders.layout().placements().into_iter();
    let panes = placements.map(|placement| {
        let tabs = &folders.pane(placement.pane).unwrap().tabs;
        let names = tabs.iter().map(|tab| {
            let mark = if tab == tabs.current() { "*" } else { "" };
            let (kind, path) = match tab {
                TabContent::Folder(path) => ("", path),
                TabContent::File(path) => ("file:", path),
                TabContent::Viewed(path) => ("viewed:", path),
                TabContent::Played(path) => ("played:", path),
                TabContent::Archive(path) => ("archive:", path),
                TabContent::Page(path) => ("page:", path),
                TabContent::Website { folder, .. } => ("website:", folder),
                TabContent::Terminal(path) => ("terminal:", path),
                TabContent::Start(path) => ("start:", path),
                TabContent::Visit(path) => ("visit:", path),
                TabContent::Repository(path) => ("repository:", path),
                TabContent::Insight(path) => ("insight:", path),
                TabContent::Usage(path) => ("usage:", path),
                TabContent::Changes(path) => ("changes:", path),
                TabContent::FileHistory(path) => ("file history:", path),
                TabContent::FolderHistory(path) => ("folder history:", path),
                TabContent::Change { file, .. } => ("change:", file),
                TabContent::Commit { repository, .. } => ("commit:", repository),
            };
            format!("{mark}{kind}{}", path.name().unwrap().display())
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
    let (before, after) = (before.tabs.unwrap(), after.tabs.unwrap());
    assert_eq!(describe(&after), describe(&before));
    assert_eq!(describe(&after)[0].0, "a *file:b");
    assert_eq!(*after.focused().tabs.current(), folder("c"));
    // Written again, nothing changes any more.
    let again = Session {
        tabs: Some(after.clone()),
        ..Session::default()
    };
    assert_eq!(Session::parse(&again.to_text()), (again, true));
}

/// What was in the tabs of the only pane, after the next start.
fn after_a_start(tabs: impl IntoIterator<Item = TabContent>, current: usize) -> String {
    let mut tabs = tabs.into_iter();
    let mut open = Workspace::new(tabs.next().unwrap());
    for tab in tabs {
        open.focused_mut().tabs.open(tab);
    }
    open.focused_mut().tabs.select(current);
    let session = Session {
        tabs: Some(open),
        ..Session::default()
    };
    let (read, understood) = Session::parse(&session.to_text());
    assert!(understood);
    describe(&read.tabs.unwrap()).remove(0).0
}

#[test]
fn a_visit_is_over_by_the_next_start() {
    let visit = || TabContent::Visit(path("x"));
    let tabs = || [folder("a"), visit(), folder("b")];
    assert_eq!(after_a_start(tabs(), 0), "*a b");
    assert_eq!(after_a_start(tabs(), 1), "a *b");
    assert_eq!(after_a_start(tabs(), 2), "a *b");
    assert_eq!(after_a_start([folder("a"), visit()], 1), "*a");
    // A pane cannot be empty.
    assert_eq!(after_a_start([visit()], 0), "*x");
}

#[test]
fn a_restored_session_can_be_worked_with() {
    let (session, _) = Session::parse(&session().to_text());
    let mut folders = session.tabs.unwrap();
    let ids: std::collections::HashSet<_> = folders
        .layout()
        .dividers()
        .iter()
        .map(|divider| divider.split)
        .collect();
    assert_eq!(ids.len(), 2);
    folders.split(folders.focused().id(), Side::Left, folder("new"));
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
    let names: Vec<_> = describe(&session.tabs.unwrap())
        .into_iter()
        .map(|(names, _)| names)
        .collect();
    assert_eq!(names, ["a *file:b", "*terminal:d"]);
    for text in ["", "{", "[]", r#"{"version": 1, "panes": {"tabs": []}}"#] {
        assert_eq!(Session::parse(text).0, Session::default(), "{text}");
    }
}

#[test]
fn windows_keep_a_useful_size() {
    assert_eq!(WindowSize::new(1.0, 1e9, false).size(), (480.0, 16_000.0));
}
