//! Tests of slides that were made by an office program.

use onyx_preview::testing::{FakeOffice, set_office, slides};
use onyx_testkit::Tree;

use super::*;
use crate::document_view::tests::open_in;

async fn begin(notes: &[&str], cx: &mut TestAppContext) -> Hall {
    let tree = Tree::new(&[]);
    tree.write_bytes("talk.odp", &slides(notes));
    set_office(tree.path().as_path(), FakeOffice::Makes(pdf(4)));
    let mut hall = Hall::begin_with(open_in(tree, "talk.odp", cx).await);
    if hall.read(|talk| talk.window(Part::Speaker).is_none()) {
        hall.keys(Part::Audience, "p");
    }
    hall
}

#[gpui_kit::test]
async fn the_speaker_reads_the_notes_of_the_slide_that_is_on(cx: &mut TestAppContext) {
    let mut hall = begin(&["Welcome", "Two", "Three", ""], cx).await;
    assert!(hall.labels(Part::Speaker, "Three"));
    hall.keys(Part::Speaker, "left");
    assert!(hall.labels(Part::Speaker, "Two") && !hall.labels(Part::Speaker, "Three"));
    hall.keys(Part::Speaker, "end");
    assert!(hall.labels(Part::Speaker, "No notes for this slide"));
    assert!(!hall.labels(Part::Audience, "No notes for this slide"));
}

#[gpui_kit::test]
async fn notes_that_belong_to_other_slides_are_not_shown(cx: &mut TestAppContext) {
    let hall = begin(&["One", "Two", "Three"], cx).await;
    assert!(!hall.labels(Part::Speaker, "Three"));
    assert!(!hall.labels(Part::Speaker, "No notes for this slide"));
}
