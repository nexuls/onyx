//! [`Landing`]: where a dragged tab would go if it were dropped now.

use crate::{Area, PaneId, Side};

/// How far from an edge, as a part of the pane, a drop still means "beside".
const EDGE: f32 = 0.26;

/// A place for a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// Among the tabs of a pane.
    Strip {
        /// Which pane.
        pane: PaneId,
        /// Where among its other tabs.
        position: usize,
    },
    /// After the tabs of a pane.
    Pane(PaneId),
    /// In a new pane beside this one.
    Edge {
        /// The pane that gives half of its space.
        pane: PaneId,
        /// Where the new one goes.
        side: Side,
    },
}

impl Landing {
    /// The pane it refers to.
    #[must_use]
    pub const fn pane(self) -> PaneId {
        match self {
            Self::Strip { pane, .. } | Self::Pane(pane) | Self::Edge { pane, .. } => pane,
        }
    }

    /// The place among other tabs, if one was chosen.
    #[must_use]
    pub const fn position(self) -> Option<usize> {
        match self {
            Self::Strip { position, .. } => Some(position),
            Self::Pane(_) | Self::Edge { .. } => None,
        }
    }

    /// What a drop on the content of a pane means: beside it near an edge, and
    /// among its tabs in the middle. The point must lie inside the area.
    #[must_use]
    pub fn on_content(pane: PaneId, area: Area, x: f32, y: f32) -> Self {
        let (across, down) = ((x - area.left) / area.width, (y - area.top) / area.height);
        // Measured in parts of the pane, so that a wide and flat pane offers its
        // short sides as readily as its long ones.
        let nearest = [
            (across, Side::Left),
            (1.0 - across, Side::Right),
            (down, Side::Top),
            (1.0 - down, Side::Bottom),
        ]
        .into_iter()
        .min_by(|(one, _), (other, _)| one.total_cmp(other));
        match nearest {
            Some((distance, side)) if distance < EDGE => Self::Edge { pane, side },
            _ => Self::Pane(pane),
        }
    }
}

/// The position a tab has among `others`, when its left edge is this far into a
/// strip of tabs with equal width.
#[must_use]
pub fn strip_position(left: f32, tab_width: f32, others: usize) -> usize {
    if tab_width <= 0.0 {
        return others;
    }
    let position = (left / tab_width).round().max(0.0);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "positive, and limited right after"
    )]
    let position = position as usize;
    position.min(others)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_split_and_the_middle_joins() {
        let pane = PaneId(3);
        let area = Area {
            left: 100.0,
            top: 50.0,
            width: 400.0,
            height: 200.0,
        };
        let on = |x, y| Landing::on_content(pane, area, x, y);
        let edge = |side| Landing::Edge { pane, side };
        assert_eq!(on(110.0, 150.0), edge(Side::Left));
        assert_eq!(on(480.0, 140.0), edge(Side::Right));
        assert_eq!(on(300.0, 60.0), edge(Side::Top));
        assert_eq!(on(300.0, 240.0), edge(Side::Bottom));
        assert_eq!(on(300.0, 150.0), Landing::Pane(pane));
    }

    #[test]
    fn a_tab_changes_places_when_it_is_half_way() {
        assert_eq!(strip_position(-40.0, 100.0, 3), 0);
        assert_eq!(strip_position(49.0, 100.0, 3), 0);
        assert_eq!(strip_position(51.0, 100.0, 3), 1);
        assert_eq!(strip_position(900.0, 100.0, 3), 3);
        assert_eq!(strip_position(10.0, 0.0, 2), 2);
    }
}
