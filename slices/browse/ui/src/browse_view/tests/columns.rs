//! Tests of making columns wider and narrower.

use onyx_browse::Column;

use super::*;

fn widths(view: &BrowseView) -> [u16; 2] {
    let widths = view.settings().columns;
    [Column::Size, Column::Modified].map(|column| widths.get(column))
}

#[gpui_kit::test]
async fn an_edge_follows_the_pointer_and_a_double_click_resets_it(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 22"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a", "b"]);
    let events = screen.events();
    assert_eq!(screen.read(widths), [88, 136]);
    for (label, by, wanted) in [
        ("Resize date", -40.0, [88, 176]),
        ("Resize size", -20.0, [108, 176]),
        ("Resize size", 50.0, [58, 176]),
    ] {
        let from = screen.center(label);
        let to = from + gpui_kit::point(px(by), px(0.0));
        screen.pull(from, to, Modifiers::none());
        screen.release(to, Modifiers::none());
        assert_eq!(screen.read(widths), wanted, "{label} by {by}");
        assert_eq!(events.try_recv(), Ok(BrowseEvent::SettingsChanged));
    }
    // It neither sorted nor drew a rubber band.
    assert_eq!(screen.read(names), ["a", "b"]);
    assert_eq!(screen.read(|view| view.selection.count()), 0);
    screen.click("Resize date", MouseButton::Left, Modifiers::none(), 2);
    assert_eq!(screen.read(widths), [58, 136]);
}

#[gpui_kit::test]
async fn a_focused_column_is_resized_with_keys(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a"]);
    screen.keys("tab right shift-right shift-right");
    assert_eq!(screen.read(widths), [104, 136]);
    screen.keys("right shift-left");
    assert_eq!(screen.read(widths), [104, 128]);
}
