//! Draws the places.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    ClickEvent, Context, ElementId, Role, SharedString, Stateful, Window, div, px,
    transparent_black,
};
use onyx_core::{AbsPath, Volume};
use onyx_ui::components::CapacityBar;
use onyx_ui::tokens::{Vein, radius, space};
use onyx_ui::{ActiveStrata as _, FileTarget as _, ToHsla as _};

use super::keys::{
    CONTEXT, FirstPlace, LastPlace, LeavePlaces, NextPlace, OpenPlace, OpenPlaceInNewTab,
    PreviousPlace,
};
use super::{PlaceEvent, PlacesView};
use crate::wording::{folder_icon, folder_name, volume_icon};

impl Render for PlacesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.strata().palette().muted.hsla();
        let around = self.places.around(&self.folder).cloned();
        // A mouse user knows where the pointer is and needs no second mark.
        let shows_cursor = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let cursor = self.cursor().cloned();
        let state = |folder: &AbsPath| State {
            current: around.as_ref() == Some(folder),
            cursor: cursor.as_ref() == Some(folder),
            outlined: shows_cursor && cursor.as_ref() == Some(folder),
        };
        let folders: Vec<_> = self
            .places
            .folders
            .iter()
            .map(|(kind, folder)| {
                let (icon, name) = (folder_icon(*kind), folder_name(*kind));
                place(folder, icon, name.into(), state(folder), cx).test_support()
            })
            .collect();
        let volumes: Vec<_> = self
            .places
            .volumes
            .iter()
            .enumerate()
            .map(|(position, volume)| {
                let name = SharedString::from(&volume.name);
                let state = state(&volume.folder);
                place(&volume.folder, volume_icon(volume.kind), name, state, cx)
                    .children(capacity(volume, position))
                    .test_support()
            })
            .collect();
        let title = |title: &'static str| {
            let title = div().px(space::SMALL).pt(space::MEDIUM).child(title);
            title.pb(space::TIGHT).text_xs().text_color(muted)
        };
        div()
            .id("places")
            .role(Role::List)
            .aria_label("Places")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .track_scroll(&self.scroll)
            .on_action(cx.listener(|view, _: &PreviousPlace, _, cx| view.step(-1, cx)))
            .on_action(cx.listener(|view, _: &NextPlace, _, cx| view.step(1, cx)))
            .on_action(cx.listener(|view, _: &FirstPlace, _, cx| view.step(isize::MIN, cx)))
            .on_action(cx.listener(|view, _: &LastPlace, _, cx| view.step(isize::MAX, cx)))
            .on_action(cx.listener(|view, _: &OpenPlace, _, cx| {
                view.choose(PlaceEvent::Chosen, cx);
            }))
            .on_action(cx.listener(|view, _: &OpenPlaceInNewTab, _, cx| {
                view.choose(PlaceEvent::NewTabWanted, cx);
            }))
            .on_action(cx.listener(|_, _: &LeavePlaces, _, cx| cx.emit(PlaceEvent::Left)))
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .p(space::SMALL)
            .flex()
            .flex_col()
            .children(folders)
            .when(!volumes.is_empty(), |list| list.child(title("Drives")))
            .children(volumes)
    }
}

/// The colours of drives. Coral is left out, because it looks like the warning
/// of a drive that is nearly full.
const VEINS: [Vein; 4] = [Vein::Jade, Vein::Azure, Vein::Amber, Vein::Orchid];

/// Each drive keeps its colour as long as the order holds. The name beside it
/// says the same.
fn capacity(volume: &Volume, position: usize) -> Option<impl IntoElement + use<>> {
    let vein = VEINS[position % VEINS.len()];
    let bar = CapacityBar::new(format!("Space on {}", volume.name), volume.capacity?, vein);
    // Lines up with the name, past the icon.
    Some(div().pl(px(16.0) + space::SMALL).child(bar))
}

/// What is special about a place.
#[derive(Clone, Copy)]
struct State {
    /// It holds the folder on screen.
    current: bool,
    /// The arrow keys are on it.
    cursor: bool,
    /// The user should see that they are.
    outlined: bool,
}

fn place(
    folder: &AbsPath,
    icon: IconName,
    name: SharedString,
    state: State,
    cx: &Context<PlacesView>,
) -> Stateful<gpui_kit::Div> {
    let palette = cx.strata().palette();
    let hover = palette.hover.hsla();
    let outline = if state.outlined {
        palette.accent.hsla()
    } else {
        transparent_black()
    };
    let (chosen, wanted) = (folder.clone(), folder.clone());
    let (target, into, this) = (folder.clone(), folder.clone(), cx.weak_entity());
    div()
        .id(ElementId::from(SharedString::from(
            folder.as_path().display().to_string(),
        )))
        .role(Role::Link)
        .aria_label(name.clone())
        .aria_selected(state.current)
        .when(
            state.cursor,
            StatefulInteractiveElement::aria_active_descendant,
        )
        .flex_none()
        .px(space::SMALL - px(1.0))
        .py(px(4.0))
        // Always there, so that places do not jump when the cursor moves.
        .border_1()
        .border_color(outline)
        .flex()
        .flex_col()
        .gap(space::TIGHT)
        .rounded(radius::CONTROL)
        .text_sm()
        .text_color(palette.text.hsla())
        .map(|place| {
            if state.current {
                place.bg(palette.selection.hsla())
            } else {
                place.hover(|place| place.bg(hover))
            }
        })
        .take_files(
            move |held, wish| held.fits(&target, wish),
            move |files, _, cx| {
                let into = into.clone();
                // Fails only while the window closes.
                let _ = this.update(cx, |_, cx| {
                    cx.emit(PlaceEvent::FilesDropped { files, into });
                });
            },
        )
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.emit(PlaceEvent::Chosen(chosen.clone()));
        }))
        .on_aux_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
            if event.is_middle_click() {
                cx.emit(PlaceEvent::NewTabWanted(wanted.clone()));
            }
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(space::SMALL)
                .child(
                    Icon::new(icon)
                        .with_size(px(16.0))
                        .text_color(palette.muted.hsla()),
                )
                .child(div().min_w_0().truncate().child(name)),
        )
}
