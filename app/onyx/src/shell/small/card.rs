//! Draws the small player: a card with the title of the film and its buttons above it.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Icon;
use gpui_kit::prelude::*;
use gpui_kit::{
    Bounds, Context, Entity, Focusable as _, MouseButton, MouseDownEvent, Pixels, Role, Window,
    div, point, px, size,
};
use onyx_player_ui::{Extent, PlayerView};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::tokens::{PaneSizes as _, bar, radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{Pulled, corner_at};
use crate::files::Files;
use crate::shell::Shell;

/// As wide as it gets, and at most this part of the room beside the sidebar.
const WIDTH: Pixels = px(368.0);
const PART: f32 = 0.6;

/// The least and the most height of the film. An upright one stands between black edges.
const HEIGHTS: (Pixels, Pixels) = (px(150.0), px(280.0));

/// A song needs room for its cover and its name.
const SONG: Pixels = px(210.0);

/// Keeps the corners of the film, which are square, inside of those of the card.
const AROUND: Pixels = px(4.0);

impl Shell {
    /// Draws it above the panes. `beside` is the width of the sidebar.
    pub(in crate::shell) fn small(
        &mut self,
        beside: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let film = self.small.film()?;
        // The last frame may still hold a film whose tab was just closed.
        let has_tab = |files: &Entity<Files>| files.read(cx).tab_of(&film, cx).is_some();
        if film.read(cx).extent() != Extent::Small || !self.all_files().iter().any(has_tab) {
            return None;
        }
        let room = window.viewport_size();
        let width = WIDTH.min((room.width - beside) * PART);
        let high = |shape: f32| {
            ((width - AROUND * 2.0) / shape)
                .max(HEIGHTS.0)
                .min(HEIGHTS.1)
        };
        let height = film.read(cx).shape().map_or(SONG, high);
        let whole = height + bar::FOOTER + AROUND + px(2.0);

        let card = size(width, whole);
        let corner = if let Some(part) = self.small.place {
            corner_at(part, card, room)
        } else {
            // At first above the status bar of the pane.
            let beside = cx.strata().panes.around() + space::SMALL;
            point(
                room.width - width - beside,
                room.height - whole - beside - bar::FOOTER,
            )
        };
        self.small.area = Bounds::new(corner, card);

        let palette = cx.strata().palette();
        let has_keys = film.focus_handle(cx).contains_focused(window, cx);
        let edge = if has_keys {
            palette.accent
        } else {
            palette.hairline
        };
        let card = div()
            .id("small-player")
            .role(Role::Complementary)
            .aria_label("Small player")
            .test_support()
            .absolute()
            .left(corner.x)
            .top(corner.y)
            .w(width)
            .h(whole)
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(radius::PANEL)
            .border_1()
            .border_color(edge.hsla())
            .bg(palette.sheet.hsla())
            .shadow_lg()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(Self::small_title(&film, cx))
            .child(div().flex_1().min_h_0().px(AROUND).pb(AROUND).child(film));
        Some(card)
    }

    fn small_title(film: &Entity<PlayerView>, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let icon = if film.read(cx).is_song() {
            IconName::Music
        } else {
            IconName::Film
        };
        let name = div()
            .id("small-title")
            .flex_1()
            .min_w_0()
            .h_full()
            .pl(space::SMALL)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .cursor_grab()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|shell, event: &MouseDownEvent, _, _| {
                    shell.small.hold = event.position - shell.small.area.origin;
                }),
            )
            .on_drag(Pulled, |_, _, _, cx| cx.new(|_| Pulled))
            .child(
                Icon::new(icon)
                    .size(px(14.0))
                    .text_color(palette.muted.hsla()),
            )
            .child(div().min_w_0().truncate().child(film.read(cx).title()));
        let back = film.clone();
        let back = icon_button("small-back", IconName::Maximize2, Room::Bar)
            .accessibility_label("Back to its tab")
            .tooltip("Back to its tab")
            .on_click(cx.listener(move |shell, _, window, cx| {
                shell.bring_back(&back, window, cx);
            }));
        let close = icon_button("small-close", IconName::X, Room::Bar)
            .accessibility_label("Close the film")
            .tooltip("Close the film")
            .on_click(cx.listener(|shell, _, window, cx| shell.close_small(window, cx)));
        div()
            .flex_none()
            .h(bar::FOOTER)
            .flex()
            .items_center()
            .text_size(text::SMALL)
            .child(name)
            .child(back)
            .child(close)
    }
}
