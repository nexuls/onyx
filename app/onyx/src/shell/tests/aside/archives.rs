//! Archives beside the files.

use std::ops::ControlFlow;

use onyx_archive::{Packer, Password, Recipe, Shape, Strength, pack};
use onyx_core::NonEmpty;

use super::super::archives::{pretend, zip};
use super::*;

const LIST: &str = "In the archive";

#[gpui_kit::test]
async fn the_list_of_an_archive_can_be_walked_through(cx: &mut TestAppContext) {
    pretend();
    let tree = Tree::new(&["a.txt = 1"]);
    tree.write_bytes("broken.zip", b"no archive at all");
    let things = zip(&[("docs/one.txt", "1"), ("two.txt", "2")], None);
    tree.write_bytes("things.zip", &things);
    let mut look = Look::at(&tree, "3 items", cx).await;
    look.keys("end");
    look.wait_until_shows(LIST);
    let folder = look.center("docs");
    look.click(folder, 1);
    look.wait_until_shows("one.txt");
    assert!(!look.shows("Extract all"), "nothing is taken out here");
    // The files still have their keys after a click among them.
    let other = look.center("broken.zip");
    look.click(other, 1);
    // Whatever cannot be read shows what else is known of it.
    look.wait_until_shows("Icon of the file");
    assert!(!look.shows(LIST));
}

#[gpui_kit::test]
async fn keys_stay_with_the_files_when_a_password_is_needed(cx: &mut TestAppContext) {
    pretend();
    let tree = Tree::new(&["a.txt = 1"]);
    lock(&tree);
    let mut look = Look::at(&tree, "2 items", cx).await;
    look.keys("end");
    look.wait_until_shows("The names in this archive are locked with a password.");
    look.keys("up");
    look.wait_until_shows("Text tools");
}

/// With the names locked too.
fn lock(tree: &Tree) {
    let recipe = Recipe {
        shape: Shape::SevenZip {
            password: Some(Password::new("right".to_owned())),
        },
        strength: Strength::Normal,
    };
    let path = |name| AbsPath::parse(tree.at(name)).unwrap();
    let items = NonEmpty::one(path("a.txt"));
    pack(
        &items,
        &path("things.7z"),
        &path("none"),
        &recipe,
        &mut Quiet,
    )
    .unwrap();
}

struct Quiet;

impl Packer for Quiet {
    fn go_on(&self) -> ControlFlow<()> {
        ControlFlow::Continue(())
    }

    fn expect(&mut self, _: u64, _: u64) {}

    fn done(&mut self, _: &AbsPath, _: u64, _: u64) {}

    fn problem(&mut self, words: String) {
        panic!("{words}");
    }
}
