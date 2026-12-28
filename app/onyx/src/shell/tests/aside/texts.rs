//! Tests of the editor in the sidebar, above all that nothing typed there is ever lost.

use super::super::editing::{wait_for_content, wait_for_text};
use super::*;

const IN_TAB: &str = "This file is open in a tab";
const QUESTION: &str = "Save the changes to “a.txt”?";

/// Chooses the first file and types a letter at the start of its text.
async fn typed<'a>(tree: &Tree, status: &str, cx: &'a mut TestAppContext) -> Look<'a> {
    let mut look = Look::at(tree, status, cx).await;
    look.keys("home");
    look.pass(100);
    look.wait_until_shows("Text");
    let text = look.center("Text");
    look.click(text, 1);
    look.keys(main_key!("home"));
    look.keys("x");
    look
}

impl Look<'_> {
    fn titles(&mut self) -> Vec<String> {
        // The first is the folder, whose name is made up.
        self.tabs()[1..].iter().map(ToString::to_string).collect()
    }
}

#[gpui_kit::test]
async fn a_text_is_changed_and_saved_beside_the_files(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1", "b.txt = 2"]);
    let mut look = typed(&tree, "2 items", cx).await;
    look.keys(main_key!("s"));
    wait_for_content(&tree, "a.txt", "x1", look.cx);
    // The keys go back to the files, and nothing has to be kept.
    look.keys("escape down");
    look.pass(1000);
    assert_eq!(look.titles(), [""; 0]);
    wait_for_status(&look.shell, "1 item selected, 1 byte", look.cx);
}

#[gpui_kit::test]
async fn a_changed_text_goes_into_a_tab_when_another_file_is_chosen(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1", "b.txt = 2"]);
    let mut look = typed(&tree, "2 items", cx).await;
    look.keys("escape down");
    let start = Instant::now();
    while look.titles() != ["a.txt"] {
        assert!(start.elapsed() < Duration::from_secs(10), "no tab");
        std::thread::sleep(Duration::from_millis(2));
        look.pass(10);
    }
    assert_eq!(tabs(&look.shell, look.cx).1, 0, "the folder stays in front");
    look.keys("up");
    look.wait_until_shows(IN_TAB);
    let show = look.center("Show the tab");
    look.click(show, 1);
    wait_for_text(&look.shell, true, look.cx);
    assert_eq!(look.titles(), ["a.txt"]);
    // Once it is closed, the sidebar is the place to change it again.
    look.keys(main_key!("s"));
    wait_for_content(&tree, "a.txt", "x1", look.cx);
    wait_for_text(&look.shell, false, look.cx);
    look.keys(main_key!("w"));
    look.wait_until_shows("Text");
    assert!(!look.shows(IN_TAB));
}

#[gpui_kit::test]
async fn a_tab_takes_over_the_text_from_the_sidebar(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1"]);
    let mut look = typed(&tree, "1 item", cx).await;
    look.keys("escape enter");
    wait_for_text(&look.shell, true, look.cx);
    assert_eq!(look.titles(), ["a.txt"]);
    // What was typed in the sidebar can be undone here.
    look.keys(main_key!("z"));
    wait_for_text(&look.shell, false, look.cx);
}

#[gpui_kit::test]
async fn a_changed_text_outlives_its_sidebar_and_folder(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1"]);
    let mut look = typed(&tree, "1 item", cx).await;
    look.keys("escape alt-p");
    assert_eq!(look.titles(), ["a.txt"]);
    // Open it again, since that holds for every window.
    look.keys("alt-p");
    drop(look);

    let mut look = typed(&tree, "1 item", cx).await;
    // The folder alone would take the window along, which asks.
    look.keys(main_key!("w"));
    look.wait_until_shows(QUESTION);
    look.keys("escape");
    assert_eq!(look.titles(), ["a.txt"]);
    // With another tab the folder just closes.
    look.keys(main_key!("w"));
    assert_eq!(tabs(&look.shell, look.cx).0, ["a.txt"]);
    wait_for_text(&look.shell, true, look.cx);
    assert_eq!(std::fs::read_to_string(tree.at("a.txt")).unwrap(), "1");
}

#[gpui_kit::test]
async fn closing_a_folder_leaves_its_changed_text_behind(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1"]);
    let mut look = Look::at(&tree, "1 item", cx).await;
    look.keys(main_key!("t"));
    look.keys("ctrl-tab");
    look.keys("home");
    look.pass(100);
    look.wait_until_shows("Text");
    let text = look.center("Text");
    look.click(text, 1);
    look.keys("x");
    look.keys(main_key!("w"));
    let start = Instant::now();
    while !look.tabs().contains(&"a.txt".into()) {
        assert!(start.elapsed() < Duration::from_secs(10), "no text");
        look.pass(10);
    }
    assert_eq!(look.tabs().len(), 2);
}

#[gpui_kit::test]
async fn links_open_what_onyx_can_show_and_nothing_else(cx: &mut TestAppContext) {
    use onyx_editor::Link;
    use onyx_editor_ui::EditorEvent;
    let tree = Tree::new(&["page.md = # A", "docs/run.sh = echo", "docs/run.zip = PK"]);
    let page = AbsPath::parse(tree.at("page.md")).unwrap();
    let only = Workspace::new(TabContent::File(page.clone()));
    let (window, shell) = open_with(tree.path(), only, cx).await;
    wait_for_text(&shell, false, cx);
    let editor = cx.update(|cx| {
        let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
        tab.editor().unwrap().clone()
    });
    for (link, shown) in [
        ("docs/run.sh", vec!["page.md", "run.sh"]),
        // Its folder is all that can be shown of it.
        ("docs/run.zip", vec!["page.md", "run.sh", "docs"]),
        ("docs", vec!["page.md", "run.sh", "docs", "docs"]),
    ] {
        let link = Link::parse(link, &page).unwrap();
        cx.update_window(window, |_, _, cx| {
            editor.update(cx, |_, cx| cx.emit(EditorEvent::LinkWanted(link)));
        })
        .unwrap();
        let start = Instant::now();
        while tabs(&shell, cx).0 != shown {
            assert!(start.elapsed() < Duration::from_secs(10), "{shown:?}");
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}
