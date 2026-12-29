//! Tests of talks: the tab they are given from, and what surrounds it.

use onyx_preview::testing::{pdf, read_here};

use super::super::dialog::Content;
use super::git::{click, wait_for_label, wait_until};
use super::transfers::press;
use super::*;

/// The window with a document in its second tab, which is presented.
pub(super) async fn begin(
    tree: &Tree,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    read_here();
    tree.write("paper.pdf", &pdf(9));
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    press(window, "home enter", cx);
    wait_for_label(window, "Present", cx);
    press(window, "f5", cx);
    wait_for_label(window, "Speaker view", cx);
    wait_until("the slides", cx, |cx| cx.windows().len() == 2);
    (window, shell)
}

fn asks(shell: &Entity<Shell>, cx: &mut TestAppContext) -> bool {
    cx.run_until_parked();
    cx.update(|cx| matches!(shell.read(cx).content(), Some(Content::Closing(_))))
}

#[gpui_kit::test]
async fn a_talk_goes_on_behind_other_tabs(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let (window, shell) = begin(&tree, cx).await;
    press(window, "right", cx);
    wait_for_label(window, "Presenting 2 / 9", cx);
    press(window, "ctrl-tab", cx);
    assert_eq!(tabs(&shell, cx).1, 0);
    click(window, "Presenting 2 / 9", cx);
    assert_eq!(tabs(&shell, cx).1, 1);
    // The keys are the speaker's again.
    press(window, "right", cx);
    wait_for_label(window, "Presenting 3 / 9", cx);
    // From the slides, too.
    press(window, "ctrl-tab", cx);
    let slides = cx.update(|cx| cx.windows().into_iter().find(|it| *it != window));
    press(slides.unwrap(), "p", cx);
    assert_eq!(tabs(&shell, cx).1, 1);
}

#[gpui_kit::test]
async fn closing_the_tab_asks_and_ends_the_talk(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let (window, shell) = begin(&tree, cx).await;
    press(window, main_key!("w"), cx);
    assert!(asks(&shell, cx));
    press(window, "escape", cx);
    assert!(!asks(&shell, cx));
    assert_eq!(cx.update(|cx| cx.windows().len()), 2);
    press(window, main_key!("w"), cx);
    click(window, "Close anyway", cx);
    wait_until("the end", cx, |cx| cx.windows().len() == 1);
    assert_eq!(tabs(&shell, cx).0.len(), 1);
}

#[gpui_kit::test]
async fn talks_are_given_from_tabs_only(cx: &mut TestAppContext) {
    read_here();
    let tree = Tree::new(&[]);
    tree.write("paper.pdf", &pdf(3));
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    press(window, "home space", cx);
    // On the card, and in the sidebar behind it.
    let count = |label: &'static str| {
        move |cx: &mut App| {
            let window = cx.windows()[0];
            let found = window.update(cx, |_, window, cx| {
                window.draw(cx).clear(cx);
                window.find_all_by_label(label).len()
            });
            found.unwrap()
        }
    };
    wait_until("previews", cx, |cx| count("Zoom in")(cx) == 2);
    assert_eq!(cx.update(count("Present")), 0);
    press(window, "f5", cx);
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.windows().len()), 1);
}
