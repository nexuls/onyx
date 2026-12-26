//! Tests of the frame and of how the slices work together.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{AnyWindowHandle, App, SharedString, TestAppContext, WindowOptions};
use onyx_appearance::{NoThemes, ThemeService};
use onyx_appearance_ui::Loaded;
use onyx_core::{AbsPath, EntryName, StandardFolder};
use onyx_git::{Git, Known, Looks};
use onyx_places::{Pins, Places};
use onyx_places_ui::PlaceEvent;
use onyx_testkit::Tree;
use onyx_theme::Appearance;
use onyx_transfer::PrivateClipboard;
use onyx_trash::{Mounts, Trash};
use onyx_ui::main_key;

use super::*;
use crate::keys::init as bind_keys;

mod apps;
mod branches;
mod discarding;
mod dragging;
mod editing;
mod geode;
mod geodes;
mod git;
mod pins;
mod rewriting;
mod screenshots;
mod session;
mod settings;
#[cfg(unix)]
mod shells;
mod stashes;
mod status_bar;
mod terminal;
mod transfers;
#[cfg(target_os = "linux")]
mod trash;
mod trust;
mod versions;

/// The model without a settings file, so that nothing of the user is touched.
fn model(service: Arc<dyn ThemeService>, cx: &mut App) -> Entity<AppearanceModel> {
    let loaded = Loaded::read(service, None, Appearance::Dark);
    cx.new(|cx| AppearanceModel::new(loaded, cx))
}

fn shell(
    service: Arc<dyn ThemeService>,
    folder: &AbsPath,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Shell {
    let tabs = Workspace::new(TabContent::Folder(folder.clone()));
    shell_with(service, folder, &tabs, window, cx)
}

/// With these tabs open. Whatever the tests need besides is in `folder`.
fn shell_with(
    service: Arc<dyn ThemeService>,
    folder: &AbsPath,
    tabs: &Workspace<TabContent>,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Shell {
    let model = model(service, cx);
    let places = cx.new(|cx| PlacesView::new(folder.clone(), Pins::default(), true, cx));
    let memory = cx.new(|_| Memory::read(None));
    // Neither the trash nor the clipboard of whoever runs the tests.
    let trash = Source {
        trash: Trash::new(Some(folder.join(&EntryName::parse(".trash").unwrap()))),
        mounts: Mounts::default,
    };
    let clipboard = Arc::new(PrivateClipboard::default());
    let transfers = cx.new(|_| TransferModel::new(clipboard, trash.trash.clone()));
    // Without the settings of whoever runs the tests.
    let no_settings = folder.join(&EntryName::parse(".no settings").unwrap());
    let programs = folder.join(&EntryName::parse(".programs").unwrap());
    let find_git = move || {
        // A test may bring another one.
        let git = Git::find_in(programs.as_path().as_os_str()).or_else(Git::find)?;
        Some(git.with_users_settings(no_settings.clone()))
    };
    let models = Models {
        repositories: cx
            .new(|_| Repositories::new(Arc::new(find_git), Looks::default(), Known::default())),
        appearance: model,
        places,
        memory,
        transfers,
        trash,
        terminal: Arc::new(terminal::pretend),
        shell: Program::Other("/bin/sh".into(), vec!["-i".into()]),
        apps: Arc::new(apps::Pretended),
    };
    Shell::new(models, tabs, None, window, cx)
}

async fn open(folder: AbsPath, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    let tabs = Workspace::new(TabContent::Folder(folder.clone()));
    open_with(folder, tabs, cx).await
}

async fn open_with(
    folder: AbsPath,
    tabs: Workspace<TabContent>,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    // Without this the sidebar slides, for longer than a test wants to wait.
    cx.update(|cx| cx.set_reduce_motion(true));
    // The threads of the folders may wake the interface at any time.
    cx.executor().allow_parking();
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        bind_keys(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| shell_with(Arc::new(NoThemes), &folder, &tabs, window, cx))
        })
    });
    opening.await.unwrap()
}

#[track_caller]
fn wait_for_status(shell: &Entity<Shell>, wanted: &str, cx: &mut TestAppContext) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        let status = cx.update(|cx| {
            let files = shell.read(cx).files.read(cx);
            files.view(cx).unwrap().read(cx).status()
        });
        if status == wanted {
            return;
        }
        let spent = start.elapsed();
        let in_time = spent < Duration::from_secs(10);
        assert!(in_time, "{status:?}, not {wanted:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The titles in the focused pane, and the position of the current one.
fn tabs(shell: &Entity<Shell>, cx: &mut TestAppContext) -> (Vec<SharedString>, usize) {
    cx.update(|cx| {
        let folders = shell.read(cx).files.read(cx).workspace().read(cx);
        let tabs = &folders.workspace().focused().tabs;
        let titles = tabs.iter().map(|view| folders.label(view, cx).title);
        (titles.collect(), tabs.position())
    })
}

#[gpui_kit::test]
async fn every_area_is_named_for_screen_readers(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, _) = open(tree.path(), cx).await;
    cx.run_until_parked();
    cx.update_window(window, |_, window, _| {
        for label in ["Sidebar", "Files", "Status"] {
            assert!(window.try_find_by_label(label).is_some(), "{label}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
async fn each_tab_keeps_its_place(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "docs/b = 22", "x = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);

    // The new tab starts in the same folder, and then goes its own way.
    cx.simulate_keystrokes(window, main_key!("t"));
    wait_for_status(&shell, "2 items", cx);
    cx.simulate_keystrokes(window, "down enter");
    wait_for_status(&shell, "2 items", cx);
    cx.simulate_keystrokes(window, "end");
    wait_for_status(&shell, "1 item selected, 2 bytes", cx);
    let (titles, position) = tabs(&shell, cx);
    assert_eq!((titles[1].as_ref(), position), ("docs", 1));

    cx.simulate_keystrokes(window, "ctrl-tab");
    wait_for_status(&shell, "2 items", cx);
    cx.simulate_keystrokes(window, "ctrl-tab");
    wait_for_status(&shell, "1 item selected, 2 bytes", cx);
    cx.simulate_keystrokes(window, "alt-left");
    wait_for_status(&shell, "1 item selected", cx);

    cx.simulate_keystrokes(window, main_key!("w"));
    assert_eq!(tabs(&shell, cx).0.len(), 1);
    cx.simulate_keystrokes(window, main_key!("shift-t"));
    assert_eq!(tabs(&shell, cx).1, 1);
}

#[gpui_kit::test]
async fn a_place_in_the_sidebar_opens_in_the_current_tab(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "x = 1", "y = 1"]);
    let (_, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "3 items", cx);
    let docs = AbsPath::parse(tree.at("docs")).unwrap();
    cx.update(|cx| {
        let places = shell.read(cx).places.clone();
        places.update(cx, |_, cx| cx.emit(PlaceEvent::Chosen(docs)));
    });
    wait_for_status(&shell, "1 item", cx);
    assert_eq!(tabs(&shell, cx), (vec!["docs".into()], 0));
}

#[gpui_kit::test]
async fn the_sidebar_works_with_keys_alone(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "x = 1", "y = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "3 items", cx);
    let docs = AbsPath::parse(tree.at("docs")).unwrap();
    cx.update(|cx| {
        let places = Places {
            folders: vec![
                (StandardFolder::Home, tree.path()),
                (StandardFolder::Documents, docs),
            ],
            volumes: Vec::new(),
        };
        let view = shell.read(cx).places.clone();
        view.update(cx, |view, cx| view.show(places, cx));
    });
    // The key also opens a closed sidebar, and the files have the focus after.
    cx.simulate_keystrokes(window, "f9 shift-f9 down enter");
    wait_for_status(&shell, "1 item", cx);
    cx.simulate_keystrokes(window, "down");
    wait_for_status(&shell, "1 item selected, 1 byte", cx);
    cx.simulate_keystrokes(window, "shift-f9 escape escape");
    wait_for_status(&shell, "1 item", cx);
}

#[gpui_kit::test]
async fn keys_go_to_the_files_when_what_had_them_is_gone(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    cx.simulate_keystrokes(window, "shift-f9 f9");
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "down");
    wait_for_status(&shell, "1 item selected, 1 byte", cx);
}

#[gpui_kit::test]
async fn new_tabs_look_like_the_current_one_and_so_does_the_next_start(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", ".b = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item, 1 hidden", cx);
    let settings = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let shell = shell.read(cx);
            let view = shell.files.read(cx).view(cx).unwrap().read(cx).settings();
            (view, shell.memory.read(cx).view())
        })
    };
    let first = settings(cx).0;
    cx.simulate_keystrokes(window, "alt-2");
    cx.simulate_keystrokes(window, main_key!("h"));
    wait_for_status(&shell, "2 items", cx);
    let (changed, remembered) = settings(cx);
    assert_ne!(changed, first);
    assert_eq!(remembered, changed);
    cx.simulate_keystrokes(window, main_key!("t"));
    wait_for_status(&shell, "2 items", cx);
    assert_eq!(settings(cx).0, changed);

    cx.simulate_keystrokes(window, "f9");
    let open = cx.update(|cx| shell.read(cx).memory.read(cx).sidebar().is_open());
    assert!(!open);
}

#[gpui_kit::test]
async fn panes_show_two_folders_at_once(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "x = 1", "y = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "3 items", cx);
    cx.simulate_keystrokes(window, "f3");
    wait_for_status(&shell, "3 items", cx);
    cx.simulate_keystrokes(window, "down enter");
    wait_for_status(&shell, "1 item", cx);
    assert_eq!(tabs(&shell, cx), (vec!["docs".into()], 0));

    // Keys act on the focused pane only.
    cx.simulate_keystrokes(window, "f6");
    wait_for_status(&shell, "3 items", cx);
    cx.simulate_keystrokes(window, "ctrl-shift-pagedown");
    assert_eq!(tabs(&shell, cx).0.len(), 2);
    let panes = cx.update(|cx| {
        let files = shell.read(cx).files.read(cx);
        files.workspace().read(cx).workspace().count()
    });
    assert_eq!(panes, 1, "a pane goes with its last tab");
}
