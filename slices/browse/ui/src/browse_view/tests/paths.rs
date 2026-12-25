//! Tests of typing a path.

use super::*;

#[gpui_kit::test]
async fn a_typed_path_opens_and_a_file_is_shown_in_its_folder(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "docs/b = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["docs"]);
    screen.keys(main_key!("l"));
    screen.cx.simulate_input(screen.window, "docs/b");
    screen.keys("enter");
    screen.wait_for_names(&["a", "b"]);
    screen.wait("the file", |view| cursor(view).as_deref() == Some("b"));
    // The list has the focus again, and the file is no step in the history.
    screen.keys("up");
    assert_eq!(screen.read(cursor).as_deref(), Some("a"));
    screen.keys("alt-left");
    screen.wait_for_names(&["docs"]);
}

#[gpui_kit::test]
async fn a_path_is_completed_while_it_is_typed(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/deep/", "docs/dim/", "downloads/", "data = a file"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["docs", "downloads", "data"]);
    screen.keys(main_key!("l"));
    screen.cx.simulate_input(screen.window, "do");
    wait_for_suggestions(&mut screen, &["docs", "downloads"]);
    // The first is taken, and what lies in it is offered next.
    screen.keys("tab");
    assert_eq!(
        typed(&mut screen),
        format!("docs{}", std::path::MAIN_SEPARATOR)
    );
    wait_for_suggestions(&mut screen, &["deep", "dim"]);
    screen.cx.simulate_input(screen.window, "D");
    wait_for_suggestions(&mut screen, &["deep", "dim"]);
    screen.keys("down down enter");
    let wanted = path(&tree, "docs/dim");
    screen.wait("the folder", |view| *view.folder() == wanted);
}

#[gpui_kit::test]
async fn a_suggestion_is_opened_with_the_mouse(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "x/"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["docs", "x"]);
    screen.keys(main_key!("l"));
    screen.cx.simulate_input(screen.window, "do");
    wait_for_suggestions(&mut screen, &["docs"]);
    // The row of the folder has the same label.
    let place = screen.cx.update_window(screen.window, |_, window, _| {
        let found = window.find_all_by_label("docs");
        found
            .iter()
            .map(|found| found.bounds().center())
            .min_by(|a, b| f32::from(a.y).total_cmp(&f32::from(b.y)))
    });
    let place = place.unwrap().unwrap();
    screen.pull(place, place, Modifiers::none());
    let wanted = path(&tree, "docs");
    screen.wait("the folder", |view| *view.folder() == wanted);
}

fn typed(screen: &mut Screen<'_>) -> String {
    screen.cx.update(|cx| {
        let bar = screen.view.read(cx).path_bar.read(cx);
        bar.typed(cx).unwrap().to_string()
    })
}

#[track_caller]
fn wait_for_suggestions(screen: &mut Screen<'_>, wanted: &[&str]) {
    let start = Instant::now();
    loop {
        screen.cx.run_until_parked();
        let offered = screen.cx.update(|cx| {
            let bar = screen.view.read(cx).path_bar.read(cx);
            bar.offered()
        });
        if offered == wanted {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{offered:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}
