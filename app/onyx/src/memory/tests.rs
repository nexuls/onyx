//! Tests of when files are written and what is read from them again.

use gpui_kit::TestAppContext;
use onyx_browse::Layout;
use onyx_testkit::Tree;

use super::kept::REST;
use super::*;

#[gpui_kit::test]
fn changes_are_written_once_things_rest(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let folder = tree.path();
    let memory = cx.new(|_| Memory::read(Some(&folder)));
    let mut sidebar = Sidebar::default();
    for width in [300.0, 310.0, 320.0] {
        sidebar.drag_to(width);
        memory.update(cx, |memory, cx| memory.remember_sidebar(sidebar, cx));
    }
    cx.run_until_parked();
    let read = || Memory::read(Some(&folder)).sidebar();
    assert_eq!(read(), Sidebar::default());
    cx.executor().advance_clock(REST);
    cx.run_until_parked();
    assert_eq!(read(), sidebar);
}

#[gpui_kit::test]
async fn closing_does_not_lose_the_last_change(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let folder = tree.path();
    let memory = cx.new(|_| Memory::read(Some(&folder)));
    let view = ViewSettings {
        layout: Layout::Grid,
        ..ViewSettings::default()
    };
    memory
        .update(cx, |memory, cx| {
            memory.remember_view(view, cx);
            memory.write_now(cx)
        })
        .await;
    assert_eq!(Memory::read(Some(&folder)).view(), view);
}

#[gpui_kit::test]
async fn settings_are_read_shared_and_written(cx: &mut TestAppContext) {
    let tree = Tree::new(&[r#"editor.json = {"version": 1, "wrap": false}"#]);
    let folder = tree.path();
    let memory = cx.update(|cx| {
        let mut memory = Memory::read(Some(&folder));
        memory.share(cx);
        assert!(!cx.settings::<onyx_editor::Settings>().wraps);
        cx.new(|_| memory)
    });
    cx.update(|cx| {
        onyx_ui::change_settings::<onyx_editor::Settings>(cx, |editor| editor.trims = true);
    });
    // What the settings are told comes after the update.
    cx.run_until_parked();
    cx.update(|cx| memory.read(cx).write_now(cx)).await;
    let written = std::fs::read_to_string(tree.at("editor.json")).unwrap();
    let written = <onyx_editor::Settings as onyx_fs::Stored>::parse(&written).0;
    assert!(!written.wraps && written.trims);
    assert!(!tree.at("git.json").exists(), "nothing was changed there");
}
