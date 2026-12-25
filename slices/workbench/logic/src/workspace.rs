//! [`Workspace`]: panes side by side, each with its own tabs.
//!
//! There is always at least one pane, each pane has at least one tab, and one
//! pane has the focus. The first two hold because [`Tabs`] is never empty, and
//! the last because the panes are kept in such a list as well.

use crate::{Closing, Landing, Layout, PaneId, Side, Tabs};

/// The content of a window: a [`Layout`] and the tabs of each pane in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace<T> {
    /// In the order they were made. The current one has the focus. Holds exactly
    /// the panes of `layout`.
    panes: Tabs<Pane<T>>,
    layout: Layout,
    next: u64,
}

/// A part of the workspace with tabs of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pane<T> {
    id: PaneId,
    /// What it holds.
    pub tabs: Tabs<T>,
}

impl<T> Pane<T> {
    pub(crate) const fn new(id: PaneId, tabs: Tabs<T>) -> Self {
        Self { id, tabs }
    }

    /// Its name in the layout.
    pub const fn id(&self) -> PaneId {
        self.id
    }
}

/// The place of a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    /// In which pane.
    pub pane: PaneId,
    /// Counted from the left.
    pub position: usize,
}

impl<T> Workspace<T> {
    /// One pane with one tab.
    pub const fn new(tab: T) -> Self {
        let id = PaneId(0);
        Self {
            panes: Tabs::new(Pane {
                id,
                tabs: Tabs::new(tab),
            }),
            layout: Layout::new(id),
            next: 1,
        }
    }

    /// Puts panes together that were read from a file. `panes` holds exactly those of
    /// the layout, and `next` is above every number in use.
    pub(crate) const fn assemble(panes: Tabs<Pane<T>>, layout: Layout, next: u64) -> Self {
        Self {
            panes,
            layout,
            next,
        }
    }

    /// The same panes and tabs with something else in them, such as a view for
    /// each folder. Goes through them in no useful order.
    pub fn map<U>(&self, mut change: impl FnMut(&T) -> U) -> Workspace<U> {
        let panes = self.panes.map(|pane| Pane {
            id: pane.id,
            tabs: pane.tabs.map(&mut change),
        });
        Workspace {
            panes,
            layout: self.layout.clone(),
            next: self.next,
        }
    }

    /// The pane that commands act on.
    pub const fn focused(&self) -> &Pane<T> {
        self.panes.current()
    }

    /// The pane that commands act on, to change its tabs.
    pub const fn focused_mut(&mut self) -> &mut Pane<T> {
        self.panes.current_mut()
    }

    /// The place of the tab that commands act on.
    pub const fn current(&self) -> Spot {
        let pane = self.focused();
        Spot {
            pane: pane.id,
            position: pane.tabs.position(),
        }
    }

    /// All panes, in no useful order. See [`Layout::placements`] for that.
    pub fn panes(&self) -> impl Iterator<Item = &Pane<T>> {
        self.panes.iter()
    }

    /// How many panes there are. Never zero.
    pub const fn count(&self) -> usize {
        self.panes.count()
    }

    /// A pane, if it still exists.
    pub fn pane(&self, id: PaneId) -> Option<&Pane<T>> {
        self.panes().find(|pane| pane.id == id)
    }

    /// A pane to change, if it still exists.
    pub fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane<T>> {
        self.panes.iter_mut().find(|pane| pane.id == id)
    }

    /// Where the panes lie.
    pub const fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Moves the border between two parts.
    pub fn set_share(&mut self, split: crate::SplitId, share: crate::Share) {
        self.layout.set_share(split, share);
    }

    /// The place of the first tab for which `wanted` holds.
    pub fn find(&self, wanted: impl Fn(&T) -> bool) -> Option<Spot> {
        self.panes().find_map(|pane| {
            let position = pane.tabs.iter().position(&wanted)?;
            Some(Spot {
                pane: pane.id,
                position,
            })
        })
    }

    /// Makes a pane the one that commands act on. Unknown ones change nothing.
    pub fn focus(&mut self, id: PaneId) {
        let position = self.panes().position(|pane| pane.id == id);
        if let Some(position) = position {
            self.panes.select(position);
        }
    }

    /// Moves the focus by some panes in reading order, going around at the ends.
    pub fn focus_step(&mut self, step: isize) {
        let order = self.layout.placements();
        let now = self.focused().id;
        let position = order.iter().position(|placement| placement.pane == now);
        let count = isize::try_from(order.len()).unwrap_or(1);
        let position = position.and_then(|at| isize::try_from(at).ok());
        let next = position.map(|at| (at + step).rem_euclid(count).unsigned_abs());
        if let Some(next) = next.and_then(|next| order.get(next)) {
            self.focus(next.pane);
        }
    }

    /// Puts a tab into a new pane beside another one, and focuses it.
    pub fn split(&mut self, beside: PaneId, side: Side, tab: T) {
        let id = PaneId(self.next);
        self.next += 1;
        // The focused pane is always there to fall back to.
        let known = self.pane(beside).is_some();
        let beside = if known { beside } else { self.focused().id };
        self.layout.split(beside, side, id);
        self.panes.open(Pane {
            id,
            tabs: Tabs::new(tab),
        });
    }

    /// Takes a tab out. A pane goes with its last tab, and a neighbour gets its
    /// space and the focus.
    pub fn close(&mut self, spot: Spot) -> Closing<T> {
        let Some(pane) = self.pane_mut(spot.pane) else {
            return Closing::NoSuchTab;
        };
        match pane.tabs.close(spot.position) {
            Closing::OnlyTab => self.remove(spot.pane),
            closing @ (Closing::Closed(_) | Closing::NoSuchTab) => closing,
        }
    }

    fn remove(&mut self, id: PaneId) -> Closing<T> {
        let focused = self.focused().id == id;
        let position = self.panes().position(|pane| pane.id == id);
        let (Some(position), Some(heir)) = (position, self.layout.remove(id)) else {
            return Closing::OnlyTab;
        };
        match self.panes.close(position) {
            Closing::Closed(pane) => {
                if focused {
                    self.focus(heir);
                }
                Closing::Closed(pane.tabs.into_current())
            }
            Closing::OnlyTab | Closing::NoSuchTab => Closing::OnlyTab,
        }
    }

    /// Whether moving a tab there would change anything but the focus.
    #[must_use]
    pub fn would_move(&self, from: Spot, to: Landing) -> bool {
        let alone = |pane| self.pane(pane).is_some_and(|pane| pane.tabs.count() == 1);
        match to {
            Landing::Strip { pane, position } => pane != from.pane || position != from.position,
            Landing::Pane(pane) => pane != from.pane,
            // The only tab beside itself would look just as before.
            Landing::Edge { pane, .. } => pane != from.pane || !alone(pane),
        }
    }

    /// Puts a tab elsewhere, and focuses it there.
    pub fn move_tab(&mut self, from: Spot, to: Landing) {
        let target = to.pane();
        if self.pane(target).is_none() || !self.would_move(from, to) {
            return;
        }
        if target == from.pane
            && let Landing::Strip { position, .. } = to
        {
            if let Some(pane) = self.pane_mut(target) {
                pane.tabs.move_tab(from.position, position);
            }
            return;
        }
        // The target is still there afterwards: it is another pane, or it keeps
        // at least one tab.
        let Closing::Closed(tab) = self.close(from) else {
            return;
        };
        match to {
            Landing::Edge { pane, side } => self.split(pane, side, tab),
            Landing::Strip { pane, .. } | Landing::Pane(pane) => {
                self.focus(pane);
                let tabs = &mut self.focused_mut().tabs;
                let end = tabs.count();
                tabs.open_at(to.position().unwrap_or(end), tab);
            }
        }
    }

    /// Moves the current tab one place to the left or right, and at the end of a
    /// strip into the next pane.
    pub fn move_current(&mut self, forward: bool) {
        let from = self.current();
        let last = self.focused().tabs.count() - 1;
        let within = if forward {
            (from.position < last).then_some(from.position + 1)
        } else {
            from.position.checked_sub(1)
        };
        if let Some(position) = within {
            let pane = from.pane;
            return self.move_tab(from, Landing::Strip { pane, position });
        }
        self.focus_step(if forward { 1 } else { -1 });
        let pane = self.focused();
        let position = if forward { 0 } else { pane.tabs.count() };
        let to = Landing::Strip {
            pane: pane.id,
            position,
        };
        if to.pane() != from.pane {
            self.move_tab(from, to);
        }
    }
}

#[cfg(test)]
mod tests;
