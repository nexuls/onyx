//! With real helpers, which are those of the tests of the queue.

use onyx_platform::confined::Program;
use onyx_testkit::Tree;

use super::*;
use crate::pdf::tests::PDF;
use crate::picture::Unreadable;

fn open(tree: &Tree, name: &str) -> Result<Document, PreviewError> {
    let arguments = [
        "--exact",
        "queue::tests::helper",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ];
    let program = Program::this(&arguments).unwrap();
    let desk = Desk::Helper(crate::helper::start(program));
    let path = AbsPath::parse(tree.at(name)).unwrap();
    let (answer, receiver) = async_channel::bounded(1);
    Document::open_at(desk, path, String::new(), answer);
    receiver.recv_blocking().unwrap()
}

#[test]
fn a_document_answers_questions_until_it_is_closed() {
    let tree = Tree::new(&[]);
    tree.write("a.pdf", PDF);
    let document = open(&tree, "a.pdf").unwrap();
    assert_eq!(document.contents().pages.len(), 2);
    // The file on the disk plays no part any more. Elsewhere each question gets a helper
    // of its own, which reads it again.
    if cfg!(target_os = "linux") {
        tree.write("a.pdf", "gone");
    }
    let part = PagePart {
        scale: 1.0,
        left: 0,
        top: 0,
        width: 100,
        height: 200,
    };
    let (first, words, second) = (
        document.part(0, part),
        document.words(0),
        document.part(1, part),
    );
    assert_eq!(first.recv_blocking().unwrap().unwrap().size().width, 100);
    assert!(second.recv_blocking().unwrap().is_ok());
    let words = words.recv_blocking().unwrap().unwrap();
    assert_eq!(find_in(words.all(), "ONYX").len(), 1);
    let missing = document.words(9).recv_blocking().unwrap();
    assert!(matches!(
        missing,
        Err(PreviewError::Unreadable(Unreadable::Broken))
    ));
    let late = document.words(0);
    drop(document);
    drop(late.recv_blocking());
}

#[test]
fn a_file_that_is_no_document_says_why() {
    let tree = Tree::new(&["a.pdf = %PDF-1.4"]);
    let failed = open(&tree, "a.pdf");
    assert!(matches!(
        failed,
        Err(PreviewError::Unreadable(Unreadable::Broken))
    ));
    assert!(matches!(
        open(&tree, "b.pdf"),
        Err(PreviewError::NotOpened(_))
    ));
}
