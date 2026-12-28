//! Tests of the settings that hold in every folder.

use onyx_browse::{Column, Opening};
use onyx_ui::change_settings;

use super::*;

impl Screen<'_> {
    fn change(&mut self, change: impl FnOnce(&mut Habits)) {
        self.cx.update(|cx| change_settings(cx, change));
        self.cx.run_until_parked();
    }
}

#[gpui_kit::test]
async fn one_click_opens_if_the_user_wants_it(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/inside", "x"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["docs", "x"]);
    screen.change(|habits| habits.opening = Opening::SingleClick);
    // With a key held, a click still only chooses.
    let more = screen.cx.update(|cx| Modifiers::secondary_key(cx));
    screen.click("docs", MouseButton::Left, more, 1);
    screen.wait_for_names(&["docs", "x"]);
    screen.click("docs", MouseButton::Left, Modifiers::default(), 1);
    screen.wait_for_names(&["inside"]);
}

#[gpui_kit::test]
async fn folders_are_counted_only_if_wanted(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/inside"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    let items = |view: &BrowseView| view.rows().and_then(|rows| rows.get(0)?.items());
    screen.wait("a count", |view| items(view) == Some(1));
    screen.change(|habits| habits.counts = false);
    screen.wait("no count", |view| items(view).is_none());
}

#[gpui_kit::test]
async fn the_type_is_a_column_of_its_own(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt", "b.png", "c.txt"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a.txt", "b.png", "c.txt"]);
    let view = screen.view.clone();
    screen.cx.update(|cx| {
        view.update(cx, |view, cx| {
            let mut settings = view.settings();
            settings.columns = settings.columns.show(Column::Kind, true);
            view.show_as(settings, cx);
        });
    });
    screen.cx.run_until_parked();
    screen.click("Type", MouseButton::Left, Modifiers::default(), 1);
    screen.wait_for_names(&["b.png", "a.txt", "c.txt"]);
}
