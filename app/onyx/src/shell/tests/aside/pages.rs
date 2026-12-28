//! Tests of the tabs in the sidebar beside the files.

use super::*;

#[gpui_kit::test]
async fn the_tab_stays_from_file_to_file(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/a = 1", "one = hello", "two = hello"]);
    let mut look = Look::at(&tree, "3 items", cx).await;
    look.keys("end");
    look.pass(100);
    look.wait_until_shows("Text tools");
    // A folder has no preview, but the next file has one again.
    look.keys("home");
    look.wait_until_shows("Calculate");
    assert!(look.shows("What is in the folder") && !look.shows("Preview"));
    look.keys("end");
    look.wait_until_shows("Text tools");
    let details = look.center("Details");
    look.click(details, 1);
    look.wait_until_shows("Properties");
    look.keys("up");
    look.pass(1000);
    assert!(look.shows("Properties") && !look.shows("Text tools"));
    // The click on the tab has left the keys with the files.
    look.keys("home");
    look.pass(1000);
    assert!(look.shows("Details") && !look.shows("Checksums"));
}

#[gpui_kit::test]
async fn a_file_that_nothing_can_read_shows_its_bytes(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    tree.write_bytes("data.bin", &[1, 2, 0, 0, 0x7f]);
    let mut look = Look::at(&tree, "1 item", cx).await;
    look.keys("home");
    look.wait_until_shows("Bytes of the file");
}

#[cfg(unix)]
#[gpui_kit::test]
async fn permissions_are_changed_beside_the_files(cx: &mut TestAppContext) {
    use std::os::unix::fs::MetadataExt as _;
    const READ: &str = "Files: Everyone else can read";
    let tree = Tree::new(&["a = 1"]);
    tree.chmod("a", 0o640);
    let mode = || std::fs::metadata(tree.at("a")).unwrap().mode() & 0o777;
    let mut look = Look::at(&tree, "1 item", cx).await;
    look.keys("home");
    look.pass(100);
    let tab = look.center("Permissions");
    look.click(tab, 1);
    look.wait_until_shows(READ);
    let read = look.center(READ);
    look.click(read, 1);
    let apply = look.center("Apply");
    look.click(apply, 1);
    let start = Instant::now();
    while mode() != 0o644 {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "it did not change"
        );
        std::thread::sleep(Duration::from_millis(2));
        look.pass(10);
    }
    assert!(!look.shows("Apply"));
}
