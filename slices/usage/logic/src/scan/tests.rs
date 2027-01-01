//! Scans of temporary folders.

use std::sync::mpsc::{Receiver, channel};

use onyx_testkit::Tree;

use super::*;
use crate::tree::NodeKind;
use crate::{NodeId, Reach};

const PATIENCE: Duration = Duration::from_secs(20);

fn start(tree: &Tree, name: &str) -> (Scan, Receiver<News>) {
    let (tell, heard) = channel();
    let folder = AbsPath::parse(tree.at(name)).unwrap();
    let scan = Scan::start(folder, move |news| drop(tell.send(news)));
    (scan, heard)
}

fn scanned(tree: &Tree, name: &str) -> Result<Arc<UsageTree>, FolderError> {
    let (_scan, heard) = start(tree, name);
    loop {
        if let News::Done(result) = heard.recv_timeout(PATIENCE).unwrap() {
            return result;
        }
    }
}

fn named(tree: &UsageTree, folder: NodeId, name: &str) -> NodeId {
    let mut children = tree.children(folder).iter().copied();
    let is_it = |id: &NodeId| {
        let node = tree.node(*id);
        node.name.as_ref().is_some_and(|it| it.as_os_str() == name)
    };
    children.find(is_it).unwrap()
}

#[test]
fn everything_below_a_folder_is_added_up() {
    let files = Tree::new(&["in/a/deep/x = 1", "in/a/y = 1", "in/b/z = 1", "out = 1"]);
    files.write_bytes("in/a/deep/big", &vec![7; 3_000_000]);
    let tree = scanned(&files, "in").unwrap();
    let root = tree.node(UsageTree::ROOT);
    assert!(root.size >= ByteSize::new(3_000_000) && root.size < ByteSize::new(3_500_000));
    assert_eq!(root.items, 7);
    assert!(root.modified.is_some());
    assert_eq!((tree.missed(), tree.elsewhere()), (0, 0));
    let a = named(&tree, UsageTree::ROOT, "a");
    assert_eq!(tree.children(UsageTree::ROOT)[0], a);
    let big = named(&tree, named(&tree, a, "deep"), "big");
    assert_eq!(tree.node(big).kind, NodeKind::File);
    assert_eq!(tree.path(big).as_path(), files.at("in/a/deep/big"));
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a temporary file gets a second name"
)]
fn a_file_with_two_names_counts_once() {
    let files = Tree::new(&["a/", "b/"]);
    files.write_bytes("a/one", &vec![7; 2_000_000]);
    std::fs::hard_link(files.at("a/one"), files.at("b/two")).unwrap();
    let tree = scanned(&files, "").unwrap();
    let size = tree.node(UsageTree::ROOT).size;
    // Windows has no numbers for files that are cheap to ask for.
    let most = if cfg!(unix) { 2_500_000 } else { 4_500_000 };
    assert!(size.bytes() < most, "{size}");
}

#[cfg(unix)]
#[test]
fn links_are_not_followed_and_closed_folders_are_noted() {
    let files = Tree::new(&["in/closed/x = 1", "out/"]);
    files.write_bytes("out/big", &vec![7; 2_000_000]);
    files.link("in/link", "../out");
    files.chmod("in/closed", 0o000);
    let tree = scanned(&files, "in");
    files.chmod("in/closed", 0o700);
    let tree = tree.unwrap();
    assert!(tree.node(UsageTree::ROOT).size < ByteSize::new(1_000_000));
    // The superuser may look everywhere.
    if tree.missed() > 0 {
        let closed = named(&tree, UsageTree::ROOT, "closed");
        let kind = NodeKind::Folder(Reach::Unreadable);
        assert_eq!(tree.node(closed).kind, kind);
    }
}

#[test]
fn what_is_no_folder_is_an_error() {
    let files = Tree::new(&["file = 1"]);
    let error = scanned(&files, "file").unwrap_err();
    assert!(matches!(error, FolderError::NotAFolder));
    let error = scanned(&files, "gone").unwrap_err();
    assert!(matches!(error, FolderError::Missing));
}

#[test]
fn a_dropped_scan_says_nothing_more() {
    let files = Tree::new(&["a/b/c = 1"]);
    let (scan, heard) = start(&files, "");
    drop(scan);
    // The channel closes when its thread ends. What came before the drop is fine.
    while let Ok(news) = heard.recv_timeout(PATIENCE) {
        drop(news);
    }
}
