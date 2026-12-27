//! Tests of one page, or two, at a time.

use super::*;

/// One notch of a wheel, down if it is negative.
fn wheel(look: &mut Look, lines: f32) {
    look.draw();
    let position = look.read(|view, _| view.scroll.bounds().center());
    look.hand.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Lines(point(0.0, lines)),
        ..ScrollEvent::default()
    });
    look.hand
        .executor()
        .advance_clock(Duration::from_millis(300));
    look.draw();
}

fn shown(look: &Look) -> std::ops::Range<usize> {
    look.read(|view, _| view.current_pages())
}

#[gpui_kit::test]
async fn one_page_is_turned_by_keys_and_by_the_wheel(cx: &mut TestAppContext) {
    let mut look = open(&pdf(9), cx).await;
    look.keys("ctrl-g 4 enter s");
    assert_eq!(shown(&look), 3..4);
    look.keys("right right left");
    assert_eq!(shown(&look), 4..5);
    wheel(&mut look, -3.0);
    assert_eq!(shown(&look), 5..6);
    wheel(&mut look, 3.0);
    assert_eq!(shown(&look), 4..5);
    look.keys("end right down pagedown");
    wheel(&mut look, -3.0);
    assert_eq!(shown(&look), 8..9);
    look.keys("home left up");
    wheel(&mut look, 3.0);
    assert_eq!(shown(&look), 0..1);
    // Back among all of them, the same page is in sight.
    look.keys("right right a");
    assert_eq!(
        (look.page(), look.read(|view, _| view.zoom)),
        (2, Zoom::Usual)
    );
}

#[gpui_kit::test]
async fn a_large_page_is_seen_to_its_end_before_the_next(cx: &mut TestAppContext) {
    let mut look = open(&pdf(9), cx).await;
    // From the whole page to the usual size, which is higher than the window.
    look.keys("s 0");
    let way = |look: &Look| look.read(|view, _| f32::from(view.scroll.offset().y));
    look.keys("pagedown");
    assert_eq!(shown(&look), 0..1);
    assert!(way(&look) < 0.0);
    for _ in 0..20 {
        if shown(&look) != (0..1) {
            break;
        }
        look.keys("pagedown");
    }
    assert_eq!((shown(&look), way(&look)), (1..2, 0.0));
    // The way back begins at the bottom.
    look.keys("pageup");
    assert_eq!(shown(&look), 0..1);
    assert!(way(&look) < 0.0);
}

#[gpui_kit::test]
async fn two_pages_stay_together(cx: &mut TestAppContext) {
    let mut look = open(&pdf(9), cx).await;
    look.keys("ctrl-g 4 enter d");
    assert_eq!(shown(&look), 2..4);
    look.keys("right");
    assert_eq!(shown(&look), 4..6);
    look.wait(DocumentView::is_settled);
    look.wait(|view| view.words(5).is_some());
    look.keys("left left");
    assert_eq!(shown(&look), 0..2);
    look.keys("end");
    assert_eq!(shown(&look), 8..9);
    // What is found is brought to where it can be seen.
    look.keys("home ctrl-f");
    look.hand.simulate_input("page 6");
    look.wait(|view| view.find.as_ref().is_some_and(|find| !find.is_searching()));
    look.wait(DocumentView::is_settled);
    assert_eq!(shown(&look), 4..6);
}

#[gpui_kit::test]
async fn a_shorter_file_still_has_a_page_to_show(cx: &mut TestAppContext) {
    let mut look = open(&pdf(9), cx).await;
    look.keys("s end");
    look.tree.write("paper.pdf", &pdf(4));
    look.wait(|view| view.count() == 4 && view.is_settled());
    assert_eq!(shown(&look), 3..4);
}
