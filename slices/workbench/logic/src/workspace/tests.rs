//! Tests of panes and tabs together.

use std::collections::BTreeSet;

use proptest::prelude::*;

use super::*;

/// The tabs of each pane in reading order.
fn seen(workspace: &Workspace<u32>) -> Vec<Vec<u32>> {
    let placements = workspace.layout().placements();
    let panes = placements.iter().map(|found| {
        let pane = workspace.pane(found.pane).unwrap();
        pane.tabs.iter().copied().collect()
    });
    panes.collect()
}

fn spot(workspace: &Workspace<u32>, tab: u32) -> Spot {
    workspace.find(|found| *found == tab).unwrap()
}

/// Tabs 0 and 1 on the left, 2 on the right with the focus.
fn two_panes() -> Workspace<u32> {
    let mut workspace = Workspace::new(0);
    workspace.focused_mut().tabs.open(1);
    let left = workspace.focused().id();
    workspace.split(left, Side::Right, 2);
    workspace
}

#[test]
fn a_tab_can_be_dropped_into_a_strip_or_beside_a_pane() {
    let mut workspace = two_panes();
    let right = spot(&workspace, 2).pane;
    let to = Landing::Strip {
        pane: right,
        position: 0,
    };
    workspace.move_tab(spot(&workspace, 0), to);
    assert_eq!(seen(&workspace), [vec![1], vec![0, 2]]);

    let to = Landing::Edge {
        pane: right,
        side: Side::Bottom,
    };
    workspace.move_tab(spot(&workspace, 0), to);
    assert_eq!(seen(&workspace), [vec![1], vec![2], vec![0]]);
    assert_eq!(*workspace.focused().tabs.current(), 0);
}

#[test]
fn a_pane_goes_with_its_last_tab() {
    let mut workspace = two_panes();
    assert_eq!(workspace.close(spot(&workspace, 2)), Closing::Closed(2));
    assert_eq!(seen(&workspace), [vec![0, 1]]);
    assert_eq!(*workspace.focused().tabs.current(), 1);
    assert_eq!(workspace.close(spot(&workspace, 1)), Closing::Closed(1));
    assert_eq!(workspace.close(spot(&workspace, 0)), Closing::OnlyTab);
}

#[test]
fn the_only_tab_of_a_pane_cannot_be_split_off_from_itself() {
    let workspace = two_panes();
    let from = spot(&workspace, 2);
    let beside_itself = Landing::Edge {
        pane: from.pane,
        side: Side::Left,
    };
    assert!(!workspace.would_move(from, beside_itself));
    assert!(!workspace.would_move(from, Landing::Pane(from.pane)));
}

#[test]
fn keys_carry_a_tab_through_all_panes() {
    let mut workspace = two_panes();
    workspace.focus_step(1);
    assert_eq!(*workspace.focused().tabs.current(), 1);
    workspace.focused_mut().tabs.select(0);
    workspace.move_current(true);
    assert_eq!(seen(&workspace), [vec![1, 0], vec![2]]);
    workspace.move_current(true);
    assert_eq!(seen(&workspace), [vec![1], vec![0, 2]]);
    workspace.move_current(false);
    assert_eq!(seen(&workspace), [vec![1, 0], vec![2]]);
}

proptest! {
    /// Whatever the user does, no tab is lost or doubled, and the tree and the
    /// list of panes agree.
    #[test]
    fn no_tab_is_ever_lost(steps in prop::collection::vec((0..5u8, 0..8u32, 0..8u32, 0..4usize), 1..40)) {
        let sides = [Side::Left, Side::Right, Side::Top, Side::Bottom];
        let mut workspace = Workspace::new(0);
        let mut tabs = BTreeSet::from([0]);
        let mut next = 1;
        for (kind, a, b, n) in steps {
            let nth = |n: u32| *tabs.iter().nth(n as usize % tabs.len()).unwrap();
            let (from, near) = (spot(&workspace, nth(a)), spot(&workspace, nth(b)));
            match kind {
                0 => {
                    workspace.split(near.pane, sides[n], next);
                    tabs.insert(next);
                    next += 1;
                }
                1 => workspace.move_tab(from, Landing::Strip { pane: near.pane, position: n }),
                2 => workspace.move_tab(from, Landing::Edge { pane: near.pane, side: sides[n] }),
                3 => workspace.move_current(n % 2 == 0),
                _ => {
                    if let Closing::Closed(tab) = workspace.close(from) {
                        tabs.remove(&tab);
                    }
                }
            }
            let mut found: Vec<_> = seen(&workspace).into_iter().flatten().collect();
            found.sort_unstable();
            prop_assert_eq!(found, tabs.iter().copied().collect::<Vec<_>>());
            prop_assert_eq!(workspace.layout().placements().len(), workspace.count());
        }
    }
}
