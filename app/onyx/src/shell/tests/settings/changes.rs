//! Tests of what settings do in the window.

use onyx_browse::Habits;
use onyx_core::CommandLine;
use onyx_settings::{General, NewTab};
use onyx_terminal::OpenHere;
use onyx_ui::change_settings;

use super::*;

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

#[gpui_kit::test]
async fn a_new_tab_opens_the_chosen_folder(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "x = 1", "y = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    let docs = path(&tree, "docs");
    cx.update(|cx| {
        change_settings::<General>(cx, |general| {
            general.new_tab = NewTab::Folder;
            general.new_tab_folder = Some(docs);
        });
    });
    cx.simulate_keystrokes(window, main_key!("t"));
    wait_for_status(&shell, "1 item", cx);
    assert_eq!(tabs(&shell, cx).0[1], "docs");
    // From any tab, the next one comes after all others.
    cx.simulate_keystrokes(window, main_key!("1"));
    assert_eq!(tabs(&shell, cx).1, 0);
    cx.simulate_keystrokes(window, main_key!("t"));
    let (names, current) = tabs(&shell, cx);
    assert_eq!((names.len(), current), (3, 2));
}

#[gpui_kit::test]
async fn folders_keep_a_view_of_their_own(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "x = 1", "y = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    cx.update(|cx| change_settings::<Habits>(cx, |habits| habits.remembers = true));
    let layout = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let view = shell.read(cx).files.read(cx).view(cx).unwrap();
            view.read(cx).settings().layout
        })
    };
    wait_for_status(&shell, "3 items", cx);
    cx.simulate_keystrokes(window, "down enter");
    wait_for_status(&shell, "1 item", cx);
    cx.simulate_keystrokes(window, "alt-2");
    assert_eq!(layout(cx), Layout::Grid);
    cx.simulate_keystrokes(window, "alt-up");
    wait_for_status(&shell, "1 item selected", cx);
    assert_eq!(layout(cx), Layout::List);
    cx.simulate_keystrokes(window, "enter");
    wait_for_status(&shell, "1 item", cx);
    assert_eq!(layout(cx), Layout::Grid);
}

#[gpui_kit::test]
async fn a_terminal_opens_where_the_user_wants_it(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "x = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    let choose = |cx: &mut TestAppContext, program: Option<&str>| {
        let program = program.and_then(CommandLine::parse);
        cx.update(|cx| {
            change_settings::<onyx_terminal::Settings>(cx, |it| {
                it.open_here = OpenHere::Other;
                it.other_terminal = program;
            });
        });
    };
    // The terminal app: that of the system, or the one that is named.
    choose(cx, None);
    cx.simulate_keystrokes(window, "home f4");
    cx.run_until_parked();
    assert!(tree.at("docs/terminal").exists());
    choose(cx, Some("mkdir named"));
    cx.simulate_keystrokes(window, "f4");
    cx.run_until_parked();
    let begun = std::time::Instant::now();
    while !tree.at("docs/named").exists() {
        assert!(begun.elapsed() < std::time::Duration::from_secs(10));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(tabs(&shell, cx).0.len(), 1);

    cx.update(|cx| {
        change_settings::<onyx_terminal::Settings>(cx, |it| it.open_here = OpenHere::Tab);
    });
    cx.simulate_keystrokes(window, "f4");
    cx.run_until_parked();
    let content = cx.update(|cx| {
        let files = shell.read(cx).files.read(cx);
        files.current(cx).read(cx).content(cx)
    });
    assert_eq!(content, TabContent::Terminal(path(&tree, "docs")));
}
