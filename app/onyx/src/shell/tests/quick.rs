//! Tests of the quick preview, and of pictures in tabs. The pictures cannot be read here,
//! since only the app itself can start the program for that.

use super::super::dialog::Content;
use super::editing::wait_for_text;
use super::transfers::press;
use super::*;

const PICTURES: &[&str] = &["a.gif = GIF89a", "b.txt = 1", "c.gif = GIF89a", "d/"];

/// The name of the file on the card.
fn on_card(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Option<String> {
    cx.run_until_parked();
    cx.update(|cx| match shell.read(cx).content() {
        Some(Content::QuickPreview(card)) => Some(name(card.read(cx).path())),
        _ => None,
    })
}

fn name(path: &AbsPath) -> String {
    path.name().unwrap().display().to_string()
}

/// Waits until the current tab shows this picture.
#[track_caller]
fn wait_for_picture(shell: &Entity<Shell>, wanted: &str, cx: &mut TestAppContext) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        let shown = cx.update(|cx| {
            let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
            tab.viewer().map(|viewer| name(viewer.read(cx).path()))
        });
        if shown.as_deref() == Some(wanted) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{shown:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[gpui_kit::test]
async fn space_shows_what_is_chosen_and_puts_it_away(cx: &mut TestAppContext) {
    let tree = Tree::new(PICTURES);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "4 items", cx);
    press(window, "space", cx);
    assert_eq!(on_card(&shell, cx), None, "nothing is chosen");

    press(window, "home down space", cx);
    assert_eq!(on_card(&shell, cx).as_deref(), Some("a.gif"));
    // The choice behind goes along, and stops at the ends.
    press(window, "right down", cx);
    assert_eq!(on_card(&shell, cx).as_deref(), Some("c.gif"));
    press(window, "right left", cx);
    assert_eq!(on_card(&shell, cx).as_deref(), Some("b.txt"));
    press(window, "space", cx);
    assert_eq!(on_card(&shell, cx), None);
    wait_for_status(&shell, "1 item selected, 1 byte", cx);

    // The keys are back, and Enter opens what the card shows.
    press(window, "space enter", cx);
    wait_for_text(&shell, false, cx);
    assert_eq!(tabs(&shell, cx).0[1], "b.txt");
}

#[gpui_kit::test]
async fn the_card_goes_when_its_file_is_gone(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.gif = GIF89a"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    press(window, "home space", cx);
    assert!(on_card(&shell, cx).is_some());
    tree.remove("a.gif");
    let start = Instant::now();
    while on_card(&shell, cx).is_some() {
        assert!(start.elapsed() < Duration::from_secs(10), "still there");
        cx.executor().advance_clock(Duration::from_millis(50));
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[gpui_kit::test]
async fn pictures_open_in_a_tab_of_their_own(cx: &mut TestAppContext) {
    let tree = Tree::new(PICTURES);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "4 items", cx);
    press(window, "home down enter", cx);
    wait_for_picture(&shell, "a.gif", cx);
    assert_eq!(
        tabs(&shell, cx),
        (vec![tabs(&shell, cx).0[0].clone(), "a.gif".into()], 1)
    );

    // The same file has one tab, and another one can wait behind.
    press(window, "ctrl-tab enter", cx);
    wait_for_picture(&shell, "a.gif", cx);
    press(window, "ctrl-tab end", cx);
    press(window, main_key!("enter"), cx);
    let start = Instant::now();
    while tabs(&shell, cx).0.len() < 3 {
        assert!(start.elapsed() < Duration::from_secs(10), "no third tab");
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(2));
    }
    let (titles, position) = tabs(&shell, cx);
    assert_eq!(position, 0);
    assert!(titles.contains(&"c.gif".into()), "{titles:?}");
}

#[gpui_kit::test]
async fn a_picture_goes_along_when_it_is_renamed_and_comes_back(cx: &mut TestAppContext) {
    let tree = Tree::new(PICTURES);
    let path = |name| AbsPath::parse(tree.at(name)).unwrap();
    let only = Workspace::new(TabContent::Viewed(path("a.gif")));
    let (window, shell) = open_with(tree.path(), only, cx).await;
    wait_for_picture(&shell, "a.gif", cx);
    let moves = [(path("a.gif"), path("new.gif"))];
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.follow_moves(&moves, window, cx));
    })
    .unwrap();
    wait_for_picture(&shell, "new.gif", cx);
    let content = cx.update(|cx| {
        let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
        tab.content(cx)
    });
    assert_eq!(content, TabContent::Viewed(path("new.gif")));
}
