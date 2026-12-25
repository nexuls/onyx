//! Tests of sharing space between panes.

use super::*;

const A: PaneId = PaneId(0);
const B: PaneId = PaneId(1);
const C: PaneId = PaneId(2);

fn panes(layout: &Layout) -> Vec<PaneId> {
    layout.placements().iter().map(|found| found.pane).collect()
}

/// A on the left; B above C on the right.
fn three() -> Layout {
    let mut layout = Layout::new(A);
    layout.split(A, Side::Right, B);
    layout.split(B, Side::Bottom, C);
    layout
}

#[test]
fn splits_put_the_new_pane_where_it_was_asked_for() {
    let layout = three();
    assert_eq!(panes(&layout), [A, B, C]);
    let last = layout.placements()[2];
    let Area {
        left,
        top,
        width,
        height,
    } = last.area;
    assert_eq!((left, top, width, height), (0.5, 0.5, 0.5, 0.5));
    assert_eq!(last.outer, Some(Side::Bottom));

    let mut layout = Layout::new(A);
    layout.split(A, Side::Top, B);
    assert_eq!(panes(&layout), [B, A]);
}

#[test]
fn a_removed_pane_leaves_its_space_to_the_neighbour() {
    let mut layout = three();
    assert_eq!(layout.remove(A), Some(B));
    assert_eq!(panes(&layout), [B, C]);
    assert_eq!(layout.remove(C), Some(B));
    assert_eq!(layout, Layout::new(B));
    assert_eq!(layout.remove(B), None);
}

#[test]
fn only_the_chosen_divider_moves() {
    let mut layout = three();
    let dividers = layout.dividers();
    assert_eq!(dividers.len(), 2);
    layout.set_share(dividers[1].split, Share::new(0.25));
    let heights: Vec<_> = layout.placements().iter().map(|p| p.area.height).collect();
    assert_eq!(heights, [1.0, 0.25, 0.75]);
}
