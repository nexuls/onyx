//! The tabs of one pane in a row.
//!
//! Each tab is placed by hand, so that it can glide to its new place when tabs
//! come, go or change their order, and follow the pointer while it is dragged.

use std::collections::HashMap;

use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Bounds, Context, Entity, EntityId, Pixels, Role, Window, div, px};
use onyx_ui::tokens::motion;
use onyx_workbench::{Landing, PaneId, Spot};

use super::{Content, WorkspaceEvent, WorkspaceView};
use crate::tab::FLARE;
use onyx_ui::Glide;

/// Tabs shrink together when there are many, and stop here when there are few.
const WIDEST: Pixels = px(196.0);
/// The button for a new tab, with the space around it.
const PLUS: Pixels = px(32.0);

/// What is moving in a strip.
pub(super) struct StripMotion {
    tabs: HashMap<EntityId, TabMotion>,
    plus: Glide<Pixels>,
    /// The width of the strip, to tell a resize from a change of the tabs.
    width: Pixels,
}

#[derive(Clone)]
struct TabMotion {
    left: Glide<Pixels>,
    width: Glide<Pixels>,
}

/// One tab as it is drawn.
pub(super) struct Item<V> {
    pub(super) view: Entity<V>,
    pub(super) spot: Spot,
    /// On screen in this pane.
    pub(super) current: bool,
    /// Held by the pointer, and drawn here.
    pub(super) held: bool,
    /// Held by the pointer, and drawn elsewhere.
    pub(super) away: bool,
    pub(super) left: Pixels,
    pub(super) width: Pixels,
}

impl<V: Content> WorkspaceView<V> {
    /// The width of each tab when a strip holds this many.
    pub(super) fn tab_width(strip: Bounds<Pixels>, count: usize) -> Pixels {
        #[allow(clippy::cast_precision_loss, reason = "a small number of tabs")]
        let count = count.max(1) as f32;
        let room = strip.size.width - FLARE * 2.0 - PLUS;
        (room / count).clamp(px(0.0), WIDEST)
    }

    /// The tabs of a pane from left to right, with a dragged one where it would
    /// land.
    fn items(&self, pane: PaneId) -> Vec<Item<V>> {
        let Some(tabs) = self.workspace.pane(pane).map(|pane| &pane.tabs) else {
            return Vec::new();
        };
        let item = |(position, view): (usize, &Entity<V>)| Item {
            view: view.clone(),
            spot: Spot { pane, position },
            current: position == tabs.position(),
            held: false,
            away: false,
            left: px(0.0),
            width: px(0.0),
        };
        let mut items: Vec<_> = tabs.iter().enumerate().map(item).collect();
        let Some(drag) = &self.drag else {
            return items;
        };
        let from = items
            .iter()
            .position(|item| item.view.entity_id() == drag.view);
        match drag.landing {
            Some(Landing::Strip {
                pane: target,
                position,
            }) if target == pane => {
                let dragged = match from {
                    Some(from) => Some(items.remove(from)),
                    None => self.held_from_elsewhere(drag.view),
                };
                if let Some(mut dragged) = dragged {
                    dragged.held = true;
                    items.insert(position.min(items.len()), dragged);
                }
            }
            _ => {
                if let Some(item) = from.and_then(|from| items.get_mut(from)) {
                    item.away = true;
                }
            }
        }
        items
    }

    fn held_from_elsewhere(&self, view: EntityId) -> Option<Item<V>> {
        let spot = self.workspace.find(|found| found.entity_id() == view)?;
        let tabs = &self.workspace.pane(spot.pane)?.tabs;
        Some(Item {
            view: tabs.iter().nth(spot.position)?.clone(),
            spot,
            current: false,
            held: true,
            away: false,
            left: px(0.0),
            width: px(0.0),
        })
    }

    pub(super) fn strip(
        &mut self,
        pane: PaneId,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.strips.insert(pane, bounds);
        let mut items = self.items(pane);
        let width = Self::tab_width(bounds, items.len());
        let held_left = self.drag.as_ref().map(|drag| {
            let left = drag.pointer.x - drag.grab.min(width) - bounds.left();
            #[allow(clippy::cast_precision_loss, reason = "a small number of tabs")]
            let last = FLARE + width * items.len().saturating_sub(1) as f32;
            left.clamp(FLARE, last.max(FLARE))
        });

        let new_strip = !self.strip_motion.contains_key(&pane);
        let motion = self.strip_motion.entry(pane).or_insert_with(|| {
            #[allow(clippy::cast_precision_loss, reason = "a small number of tabs")]
            let end = FLARE + width * items.len() as f32;
            StripMotion {
                tabs: HashMap::new(),
                plus: Glide::from(end, window, cx),
                width: bounds.size.width,
            }
        });
        // While the window or the pane changes its size, tabs keep up with it.
        let speed = if motion.width == bounds.size.width {
            motion::normal
        } else {
            motion::none
        };
        motion.width = bounds.size.width;
        motion
            .tabs
            .retain(|view, _| items.iter().any(|item| item.view.entity_id() == *view));

        let mut end = FLARE;
        for item in &mut items {
            let left = end;
            end += width;
            let glide = motion.tabs.entry(item.view.entity_id());
            let glide = glide.or_insert_with(|| {
                // A new tab grows out of the gap between its neighbours.
                let start = if new_strip { width } else { px(0.0) };
                TabMotion {
                    left: Glide::from(left, window, cx),
                    width: Glide::from(start, window, cx),
                }
            });
            item.left = match held_left.filter(|_| item.held) {
                Some(held) => glide.left.to(held, motion::none(), window, cx),
                None => glide.left.to(left, speed(), window, cx),
            };
            item.width = glide.width.to(width, speed(), window, cx);
        }
        let plus = motion.plus.to(end, speed(), window, cx);

        // The tab on screen flares over its neighbours, and a held one is above
        // all.
        items.sort_by_key(|item| (item.held, item.current));
        let tabs: Vec<_> = items
            .iter()
            .map(|item| self.tab(item, window, cx))
            .collect();
        div()
            .id("tabs")
            .role(Role::TabList)
            .aria_label("Tabs")
            .relative()
            .size_full()
            .overflow_hidden()
            .children(tabs)
            .child(
                div()
                    .absolute()
                    .left(plus + px(4.0))
                    .top_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(
                        Button::new("new-tab")
                            .ghost()
                            .small()
                            .icon(IconName::Plus)
                            .tooltip("New tab")
                            .on_click(cx.listener(move |view, _, window, cx| {
                                view.change(window, cx, |workspace| workspace.focus(pane));
                                cx.emit(WorkspaceEvent::NewTabWanted);
                            })),
                    ),
            )
            .into_any_element()
    }
}
