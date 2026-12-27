//! Tests with pages of round sizes.

use super::*;

const A4: PageSize = PageSize {
    width: 600.0,
    height: 800.0,
};
const WIDE: PageSize = PageSize {
    width: 1200.0,
    height: 800.0,
};
const ALL: (Layout, usize) = (Layout::All, 0);
const ROOM: (f32, f32) = (1224.0, 424.0);

#[test]
fn the_widest_page_fills_the_room() {
    let shelf = Shelf::new(&[A4, WIDE], ALL, Zoom::Width, ROOM);
    assert_eq!(shelf.scale(), 1.0);
    assert_eq!(shelf.percent(), 75.0);
    assert_eq!((shelf.page(0).left, shelf.page(0).top), (312.0, 12.0));
    assert_eq!((shelf.page(1).left, shelf.page(1).top), (12.0, 824.0));
    assert_eq!(shelf.size(), (1224.0, 1636.0));
    assert_eq!(shelf.page(2), Area::default());
    assert_eq!(Shelf::new(&[A4, WIDE], ALL, Zoom::Page, ROOM).scale(), 0.5);
}

#[test]
fn only_pages_in_sight_are_visible() {
    let pages = vec![A4; 1000];
    let shelf = Shelf::new(&pages, ALL, Zoom::Scale(1.0), ROOM);
    assert_eq!(shelf.visible(0.0, 400.0), 0..1);
    assert_eq!(shelf.visible(700.0, 900.0), 0..2);
    assert_eq!(shelf.visible(9.0e6, 9.1e6), 999..1000);
    assert_eq!(shelf.at(-5.0), 0);
    assert_eq!(shelf.at(shelf.page(500).top), 500);
}

#[test]
fn points_go_to_pages_and_back() {
    let shelf = Shelf::new(&[A4, WIDE], ALL, Zoom::Scale(0.5), ROOM);
    let (page, point) = shelf.point(shelf.place(1, (30.0, 40.0)));
    assert_eq!((page, point), (1, (30.0, 40.0)));
    let place = Place {
        page: 1,
        top: 100.0,
    };
    assert_eq!(shelf.height_of(place), shelf.page(1).top + 50.0 - GAP);
    let far = Place {
        page: 1,
        top: 1.0e9,
    };
    assert_eq!(shelf.height_of(far), shelf.page(1).bottom - GAP);
}

#[test]
fn the_page_in_sight_is_the_one_with_most_of_it() {
    let shelf = Shelf::new(&[A4; 9], ALL, Zoom::Scale(1.0), ROOM);
    assert_eq!(shelf.most_seen(0.0, 900.0), 0);
    assert_eq!(shelf.most_seen(700.0, 1500.0), 1);
    // Two pages that are both seen as a whole.
    assert_eq!(shelf.most_seen(812.0, 2500.0), 1);
    assert_eq!(shelf.most_seen(9.0e9, 9.1e9), 8);
}

#[test]
fn a_point_stays_on_its_page_in_another_size() {
    let small = Shelf::new(&[A4, WIDE], ALL, Zoom::Scale(0.5), ROOM);
    let large = Shelf::new(&[A4, WIDE], ALL, Zoom::Scale(1.0), ROOM);
    assert_eq!(small.follow((0.0, 0.0), &large).1, 0.0);
    let there = small.follow(small.place(1, (30.0, 40.0)), &large);
    assert_eq!(there, large.place(1, (30.0, 40.0)));
    assert_eq!(large.follow(there, &small), small.place(1, (30.0, 40.0)));
}

#[test]
fn strange_rooms_do_no_harm() {
    for room in [(0.0, 0.0), (f32::NAN, 5.0), (1.0e9, 1.0e9)] {
        let shelf = Shelf::new(&[A4], ALL, Zoom::Page, room);
        assert!((SMALLEST..=LARGEST).contains(&shelf.scale()), "{room:?}");
    }
    assert_eq!(
        Shelf::new(&[], ALL, Zoom::Width, ROOM).visible(0.0, 1.0),
        0..0
    );
}

#[test]
fn pages_take_a_bit_less_than_the_room_at_first() {
    let shelf = Shelf::new(&[WIDE], ALL, Zoom::default(), ROOM);
    let page = shelf.page(0);
    assert_eq!((shelf.scale(), page.right - page.left), (0.88, 1056.0));
    assert_eq!(page.left, 84.0);
}

#[test]
fn one_page_or_two_are_shown_in_the_middle() {
    let pages = [A4; 5];
    let one = Shelf::new(&pages, (Layout::One, 3), Zoom::Page, ROOM);
    assert_eq!((one.shown(), one.scale(), one.size()), (3..4, 0.5, ROOM));
    assert_eq!((one.page(3).left, one.page(3).top), (462.0, 12.0));
    assert_eq!(
        (one.page(2), one.visible(0.0, 9.0)),
        (Area::default(), 3..4)
    );

    let two = Shelf::new(&pages, (Layout::Two, 3), Zoom::Page, ROOM);
    assert_eq!((two.shown(), two.most_seen(0.0, 400.0)), (2..4, 2));
    assert_eq!((two.page(2).left, two.page(3).left), (306.0, 618.0));
    for page in [2, 3] {
        let there = two.place(page, (30.0, 40.0));
        assert_eq!(two.point(there), (page, (30.0, 40.0)));
    }
    let wide = Shelf::new(&pages, (Layout::Two, 0), Zoom::Width, ROOM);
    assert_eq!((wide.page(0).left, wide.page(1).right), (12.0, 1212.0));
    // The last one has nothing beside it, and a number that is too large means that one.
    assert_eq!(
        Shelf::new(&pages, (Layout::Two, 99), Zoom::Page, ROOM).shown(),
        4..5
    );
}

#[test]
fn a_page_that_is_not_shown_does_not_make_the_others_small() {
    let one = |page| Shelf::new(&[A4, WIDE], (Layout::One, page), Zoom::Width, ROOM).scale();
    assert_eq!((one(0), one(1)), (2.0, 1.0));
}

#[test]
fn a_low_page_seen_as_a_whole_comes_before_a_high_one_below() {
    const LOW: PageSize = PageSize {
        width: 600.0,
        height: 200.0,
    };
    let shelf = Shelf::new(&[LOW, A4, LOW], ALL, Zoom::Scale(1.0), ROOM);
    assert_eq!(shelf.most_seen(0.0, 900.0), 0);
    assert_eq!(shelf.most_seen(212.0, 612.0), 1);
}
