//! Tests of choosing entries while the rows change.

use onyx_core::{Category, Entry, EntryKind};
use proptest::prelude::*;

use super::*;
use crate::Options;
use crate::contents::Contents;

fn rows<S: AsRef<str>>(names: impl IntoIterator<Item = S>) -> Rows {
    let mut contents = Contents::new(Options::default());
    contents.add(names.into_iter().map(|name| Entry {
        name: self::name(name.as_ref()),
        kind: EntryKind::Special,
        category: Category::Other,
        modified: None,
        permissions: None,
        hidden: false,
    }));
    contents.rows()
}

fn name(name: &str) -> EntryName {
    EntryName::parse(name).unwrap()
}

fn chosen(selection: &Selection, rows: &Rows) -> String {
    let chosen = rows.iter().filter(|row| selection.contains(&row.name));
    chosen.map(|row| row.name.display().to_string()).collect()
}

#[test]
fn clicks_choose_one_toggle_and_range() {
    let rows = rows(["a", "b", "c", "d", "e"]);
    let mut selection = Selection::default();
    selection.click(&rows, 1, Click::Only);
    selection.click(&rows, 3, Click::Toggle);
    assert_eq!(chosen(&selection, &rows), "bd");
    // The range starts at the last single choice, and can turn around.
    selection.click(&rows, 4, Click::Range);
    assert_eq!(chosen(&selection, &rows), "de");
    selection.click(&rows, 0, Click::Range);
    assert_eq!(chosen(&selection, &rows), "abcd");
    selection.click(&rows, 99, Click::Only);
    assert_eq!(chosen(&selection, &rows), "abcd");
}

#[test]
fn a_few_of_very_many_come_in_their_order() {
    let names = || (100..999).map(|number| number.to_string());
    let before = rows(names());
    let mut selection = Selection::default();
    for position in [700, 3, 250] {
        selection.click(&before, position, Click::Toggle);
    }
    let told = |rows: &Rows| {
        let chosen = selection.rows(rows).unwrap();
        let names: Vec<_> = chosen
            .iter()
            .map(|row| row.name.display().to_string())
            .collect();
        names.join(" ")
    };
    assert_eq!(told(&before), "103 350 800");
    // Others have come and gone, and one of the chosen as well.
    let after = rows(names().filter(|name| name != "350").chain(["0".into()]));
    assert_eq!(told(&after), "103 800");
}

#[test]
fn keys_move_the_cursor_and_stop_at_the_ends() {
    let rows = rows(["a", "b", "c"]);
    let mut selection = Selection::default();
    let mut step = |step| selection.step(&rows, step, Click::Only);
    assert_eq!(step(Step::By(1)), Some(0));
    assert_eq!(step(Step::By(1)), Some(1));
    assert_eq!(step(Step::By(10)), Some(2));
    assert_eq!(step(Step::By(-10)), Some(0));
    assert_eq!(step(Step::Last), Some(2));
    let empty = self::rows::<&str>([]);
    assert_eq!(selection.step(&empty, Step::First, Click::Only), None);
}

#[test]
fn a_box_replaces_adds_or_inverts() {
    let rows = rows(["a", "b", "c", "d", "e"]);
    let mut before = Selection::default();
    before.click(&rows, 1, Click::Only);
    let enclose = |touched: &[usize], click| {
        let mut selection = before.clone();
        // It went further before, which must leave no trace.
        selection.enclose(&rows, &before, &[0, 1, 2, 3, 4], click);
        selection.enclose(&rows, &before, touched, click);
        selection
    };
    let result = |touched, click| chosen(&enclose(touched, click), &rows);
    assert_eq!(result(&[1, 2, 3], Click::Only), "bcd");
    assert_eq!(result(&[2, 3], Click::Range), "bcd");
    assert_eq!(result(&[1, 2, 3], Click::Toggle), "cd");
    assert_eq!(result(&[], Click::Only), "");
    assert_eq!(result(&[], Click::Range), "b");

    // Drawn upwards, so the cursor is at the top and the range grows there.
    let mut selection = enclose(&[3, 2], Click::Only);
    assert_eq!(selection.step(&rows, Step::By(-1), Click::Range), Some(1));
    assert_eq!(chosen(&selection, &rows), "bcd");
}

#[test]
fn when_the_cursor_row_vanishes_its_neighbour_takes_over() {
    let mut selection = Selection::default();
    selection.click(&rows(["a", "b", "c"]), 1, Click::Only);
    let after = rows(["a", "c", "d"]);
    selection.follow(&after);
    assert_eq!(selection.count(), 0);
    assert_eq!(selection.cursor().unwrap().name, name("c"));
    selection.follow(&rows::<&str>([]));
    assert!(selection.cursor().is_none());
}

#[test]
fn an_awaited_entry_is_chosen_once_when_it_appears() {
    let mut selection = Selection::starting_at(Some(name("c")));
    assert_eq!(selection.follow(&rows(["a"])), None);
    let all = rows(["a", "b", "c"]);
    assert_eq!(selection.follow(&all), Some(2));
    assert_eq!(chosen(&selection, &all), "c");
    assert_eq!(selection.follow(&all), None);
}

#[test]
fn files_that_arrive_one_by_one_are_all_chosen() {
    let mut selection = Selection::default();
    let old = rows(["a", "b"]);
    selection.click(&old, 0, Click::Only);
    selection.expect([name("b"), name("c"), name("d")]);
    assert_eq!(selection.follow(&old), Some(1));
    assert_eq!(chosen(&selection, &old), "b");
    let all = rows(["a", "b", "c", "d"]);
    assert_eq!(selection.follow(&all), None);
    assert_eq!(chosen(&selection, &all), "bcd");

    // Whoever chooses something else is not interrupted by a late one.
    selection.expect([name("e")]);
    selection.click(&all, 0, Click::Only);
    let more = rows(["a", "e"]);
    assert_eq!(selection.follow(&more), None);
    assert_eq!(chosen(&selection, &more), "a");
}

proptest! {
    #[test]
    fn a_new_order_or_list_never_changes_which_files_are_chosen(
        before in prop::collection::btree_set("[a-d][0-9]{0,2}", 1..12),
        after in prop::collection::btree_set("[a-d][0-9]{0,2}", 0..12),
        clicks in prop::collection::vec(0..12_usize, 1..6),
    ) {
        let old = rows(&before);
        let mut selection = Selection::default();
        for click in clicks {
            selection.click(&old, click, Click::Toggle);
        }
        let was: HashSet<_> = selection.chosen.keys().cloned().collect();
        selection.follow(&rows(&after));
        let expected: HashSet<_> =
            after.iter().map(|text| name(text)).filter(|name| was.contains(name)).collect();
        let still: HashSet<_> = selection.chosen.keys().cloned().collect();
        prop_assert_eq!(still, expected);
    }
}
