//! Tests of pictures in tabs. The pictures cannot be read here,
//! since only the app itself can start the program for that.

use super::transfers::press;
use super::*;

const PICTURES: &[&str] = &["a.gif = GIF89a", "b.txt = 1", "c.gif = GIF89a", "d/"];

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
