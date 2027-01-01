//! Tests of the disk usage page in a window: the way to it, and the way out of it.

use onyx_core::{ByteSize, Capacity, Release, Volume, VolumeKind};
use onyx_places::Places;
use onyx_usage_ui::UsageView;

use super::git::{click, wait_for_label, wait_until};
use super::transfers::press;
use super::*;

fn page(shell: &Entity<Shell>, cx: &App) -> Option<Entity<UsageView>> {
    let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
    tab.usage().cloned()
}

/// Plugs in a drive whose files are in the folder.
fn plug_in(shell: &Entity<Shell>, folder: AbsPath, cx: &mut TestAppContext) {
    let size = ByteSize::new;
    let drive = Volume {
        name: "Disk".into(),
        folder,
        kind: VolumeKind::System,
        capacity: Capacity::parse(size(1000), size(400)).ok(),
        release: Release::Never,
    };
    let places = Places {
        volumes: vec![drive],
        ..Places::default()
    };
    cx.update(|cx| {
        let view = shell.read(cx).places.clone();
        view.update(cx, |view, cx| view.show(places, cx));
    });
}

#[gpui_kit::test]
async fn the_sidebar_leads_to_the_drives_and_a_result_to_a_folder(cx: &mut TestAppContext) {
    let tree = Tree::new(&["big/", "small/x = 1"]);
    tree.write_bytes("big/film", &vec![7; 3_000_000]);
    let (window, shell) = open(tree.path(), cx).await;
    click(window, "Disk usage", cx);
    // A drive that comes later is listed too.
    plug_in(&shell, tree.path(), cx);
    click(window, "Analyse Disk", cx);
    wait_until("result", cx, |cx| {
        page(&shell, cx).is_some_and(|page| page.read(cx).is_settled())
    });
    let (labels, current) = tabs(&shell, cx);
    assert_eq!(labels[current], "Usage of Disk");
    wait_for_label(window, "What takes the room", cx);
    press(window, "down enter", cx);
    press(window, onyx_ui::main_key!("enter"), cx);
    cx.update(|cx| {
        let files = shell.read(cx).files.read(cx);
        assert!(files.folder(cx).as_path().ends_with("big"));
    });
    // The page is still there, with its result.
    press(window, onyx_ui::main_key!("alt-u"), cx);
    let (labels, current) = tabs(&shell, cx);
    assert_eq!(labels[current], "Usage of Disk");
    assert_eq!(labels.len(), 3);
}

#[gpui_kit::test]
async fn a_tab_of_the_last_start_analyses_nothing(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let content = TabContent::Usage(tree.path());
    let (_, shell) = open_with(tree.path(), Workspace::new(content), cx).await;
    cx.update(|cx| {
        let page = page(&shell, cx).unwrap();
        assert_eq!(page.read(cx).title(), "Disk usage");
    });
}
