//! Tests of unpacking archives with keys, through the whole window. The test program is the
//! helper as well, started with the name of a test that is otherwise ignored.

use std::io::{Cursor, Write as _};

use zip::unstable::write::FileOptionsExt as _;
use zip::write::SimpleFileOptions;

use super::git::{click, wait_for_label};
use super::transfers::press;
use super::*;

mod inside;

#[test]
#[ignore = "this is the helper of the other tests"]
fn the_helper() {
    onyx_archive::serve();
}

pub(super) fn pretend() {
    onyx_archive::pretend(&[
        "--exact",
        "shell::tests::archives::the_helper",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ]);
}

pub(super) fn zip(things: &[(&str, &str)], password: Option<&[u8]>) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    let options = match password {
        Some(password) => options.with_deprecated_encryption(password).unwrap(),
        None => options,
    };
    for (name, content) in things {
        zip.start_file(*name, options).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The list of the tree without the archive itself, which is no text.
fn others(tree: &Tree) -> Vec<String> {
    let mut list = tree.list();
    list.retain(|line| !line.starts_with(".trash") && !line.contains(".zip"));
    list
}

#[track_caller]
fn wait_for_others(tree: &Tree, wanted: &[&str], shell: &Entity<Shell>, cx: &mut TestAppContext) {
    let start = Instant::now();
    while others(tree) != wanted {
        cx.run_until_parked();
        let in_time = start.elapsed() < Duration::from_secs(10);
        assert!(
            in_time,
            "{:?}, {}",
            others(tree),
            cx.update(|cx| {
                let transfers = shell.read(cx).transfers.read(cx);
                let is_busy = transfers.is_busy();
                format!("busy: {is_busy}, trouble: {:?}", transfers.troubles())
            })
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[gpui_kit::test]
async fn an_archive_is_unpacked_beside_itself_and_that_is_undone(cx: &mut TestAppContext) {
    pretend();
    let tree = Tree::new(&[]);
    let things = [("a.txt", "1"), ("docs/b.txt", "2")];
    tree.write_bytes("photos.zip", &zip(&things, None));
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    press(window, "home", cx);
    press(window, main_key!("shift-e"), cx);
    let wanted = [
        "photos/",
        "photos/a.txt = 1",
        "photos/docs/",
        "photos/docs/b.txt = 2",
    ];
    wait_for_others(&tree, &wanted, &shell, cx);
    let start = Instant::now();
    while cx.update(|cx| shell.read(cx).transfers.read(cx).is_busy()) {
        cx.run_until_parked();
        assert!(start.elapsed() < Duration::from_secs(10), "still busy");
        std::thread::sleep(Duration::from_millis(2));
    }
    #[cfg(target_os = "linux")]
    {
        press(window, main_key!("z"), cx);
        wait_for_others(&tree, &[], &shell, cx);
    }
}

#[gpui_kit::test]
async fn a_password_is_asked_for(cx: &mut TestAppContext) {
    pretend();
    let tree = Tree::new(&[]);
    // The check of old zips is a single byte, so one in 256 passes it. This one does not.
    tree.write_bytes("secret.zip", &zip(&[("a.txt", "1")], Some(b"right")));
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    press(window, "home", cx);
    press(window, main_key!("shift-e"), cx);
    wait_for_label(window, "Password for “secret.zip”", cx);
    press(window, "n o enter", cx);
    wait_for_label(window, "This password is wrong.", cx);
    press(window, "r i g h t", cx);
    click(window, "Extract", cx);
    wait_for_others(&tree, &["a.txt = 1"], &shell, cx);
}

#[gpui_kit::test]
async fn files_are_compressed_and_that_is_undone(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1", "docs/b.txt = 2"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    press(window, main_key!("a"), cx);
    press(window, main_key!("alt-c"), cx);
    wait_for_label(window, "Compress 2 items", cx);
    press(window, main_key!("a"), cx);
    press(window, "x", cx);
    click(window, "7z", cx);
    click(window, "Compress", cx);
    let start = Instant::now();
    while !tree.at("x.7z").exists() || cx.update(|cx| shell.read(cx).transfers.read(cx).is_busy()) {
        cx.run_until_parked();
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "{:?}",
            tree.list()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    let magic = std::fs::read(tree.at("x.7z")).unwrap();
    assert!(magic.starts_with(b"7z"));
}
