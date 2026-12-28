//! Tests of the list, also against a plain one.

use proptest::prelude::*;

use super::*;

fn tabs(count: usize, shown: usize) -> Tabs<usize> {
    let mut tabs = Tabs::new(0);
    for tab in 1..count {
        tabs.open(tab);
    }
    tabs.select(shown);
    tabs.forget_order();
    tabs
}

#[test]
fn closing_shows_a_neighbour_and_the_last_tab_stays() {
    let mut tabs = tabs(3, 1);
    assert_eq!(tabs.close(1), Closing::Closed(1));
    assert_eq!(*tabs.current(), 2);
    assert_eq!(tabs.close(1), Closing::Closed(2));
    assert_eq!(*tabs.current(), 0);
    assert_eq!(tabs.close(0), Closing::OnlyTab);
    assert_eq!(tabs.close(1), Closing::NoSuchTab);
}

#[test]
fn closing_goes_back_to_the_tab_before() {
    let mut tabs = tabs(5, 1);
    tabs.select(3);
    tabs.select(0);
    assert_eq!(tabs.close(0), Closing::Closed(0));
    assert_eq!(*tabs.current(), 3);
    // One that is not on screen changes nothing.
    assert_eq!(tabs.close(3), Closing::Closed(4));
    // Moving a tab does not make it newer.
    tabs.move_tab(2, 0);
    assert_eq!(tabs.close(0), Closing::Closed(3));
    assert_eq!(*tabs.current(), 1);
    // None of the others was on screen, so its neighbour has to do.
    assert_eq!(tabs.close(0), Closing::Closed(1));
    assert_eq!(*tabs.current(), 2);
}

#[test]
fn a_tab_can_open_after_all_others() {
    let mut tabs = tabs(3, 0);
    tabs.open_last(9);
    assert_eq!(tabs.iter().copied().collect::<Vec<_>>(), [0, 1, 2, 9]);
    assert_eq!(*tabs.current(), 9);
    // The way back leads to where it was opened.
    assert_eq!(tabs.close(3), Closing::Closed(9));
    assert_eq!(*tabs.current(), 0);
}

#[test]
fn stepping_goes_around() {
    let mut tabs = tabs(3, 2);
    tabs.select_next();
    assert_eq!(tabs.position(), 0);
    tabs.select_previous();
    assert_eq!(tabs.position(), 2);
}

proptest! {
    /// Compares each change with the same change of a plain list.
    #[test]
    fn tabs_behave_like_a_list(count in 1..6usize, shown in 0..6usize, a in 0..6usize, b in 0..6usize) {
        let shown = shown % count;
        let (from, to) = (a % count, b % count);
        let list: Vec<_> = (0..count).collect();
        let before = tabs(count, shown);
        prop_assert_eq!(before.iter().copied().collect::<Vec<_>>(), list.clone());
        prop_assert_eq!(*before.current(), shown);

        let mut moved = before.clone();
        moved.move_tab(from, to);
        let mut wanted = list.clone();
        let tab = wanted.remove(from);
        wanted.insert(to, tab);
        prop_assert_eq!(moved.iter().copied().collect::<Vec<_>>(), wanted);
        prop_assert_eq!(*moved.current(), shown);

        let mut opened = before;
        opened.open_at(a, 9);
        let mut wanted = list;
        wanted.insert(a.min(count), 9);
        prop_assert_eq!(opened.iter().copied().collect::<Vec<_>>(), wanted);
        prop_assert_eq!(*opened.current(), 9);
    }
}
