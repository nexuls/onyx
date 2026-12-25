//! One line of the sidebar, and what the mouse does with it.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClickEvent, Context, Div, DragMoveEvent, ElementId, MouseButton, Role,
    SharedString, Stateful, Window, div, px, transparent_black,
};
use onyx_core::{AbsPath, Volume};
use onyx_places::Spot;
use onyx_ui::components::CapacityBar;
use onyx_ui::tokens::{Vein, radius, space};
use onyx_ui::{ActiveStrata as _, FileTarget as _, Held, ToHsla as _, hover_on_base};

use super::{PlaceEvent, PlacesView};
use crate::wording::{face, line_id};

/// What is special about a place.
#[derive(Clone, Copy)]
pub(super) struct State {
    /// It holds the folder on screen.
    pub(super) current: bool,
    /// The arrow keys are on it.
    pub(super) cursor: bool,
    /// The user should see that they are.
    pub(super) outlined: bool,
}

/// A pinned folder on its way to another place in the list.
#[derive(Clone)]
struct DraggedPin {
    folder: AbsPath,
    name: SharedString,
}

/// What follows the pointer. The list itself changes as well.
impl Render for DraggedPin {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        div()
            .px(space::MEDIUM)
            .py(px(4.0))
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.raised.hsla())
            .text_sm()
            .text_color(palette.text.hsla())
            .opacity(0.9)
            .child(self.name.clone())
    }
}

/// `drive` counts the drives, and only means something for one.
pub(super) fn place(
    spot: Spot<'_>,
    drive: usize,
    state: State,
    cx: &Context<PlacesView>,
) -> AnyElement {
    let (icon, name) = face(spot);
    let line = line(line_id(spot), icon, &name, state, cx);
    match spot {
        Spot::Trash => trash(line, cx),
        Spot::Standard(_, folder) => leads_to(line, folder, cx),
        Spot::Pinned(folder) => pinned(leads_to(line, folder, cx), folder, name, cx),
        Spot::Drive(volume) => leads_to(line, &volume.folder, cx).children(capacity(volume, drive)),
    }
    .test_support()
    .into_any_element()
}

/// The icon and the name, without anything to do.
fn line(
    id: ElementId,
    icon: IconName,
    name: &SharedString,
    state: State,
    cx: &Context<PlacesView>,
) -> Stateful<Div> {
    let palette = cx.strata().palette();
    let hover = hover_on_base(&palette);
    let outline = if state.outlined {
        palette.accent.hsla()
    } else {
        transparent_black()
    };
    let icon = Icon::new(icon).with_size(px(16.0));
    div()
        .id(id)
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
        .child(
            div()
                .flex()
                .items_center()
                .gap(space::SMALL)
                .child(icon.text_color(palette.muted.hsla()))
                .child(div().min_w_0().truncate().child(name.clone())),
        )
}

/// Goes to a folder, and takes files for it.
fn leads_to(line: Stateful<Div>, folder: &AbsPath, cx: &Context<PlacesView>) -> Stateful<Div> {
    let (chosen, wanted) = (folder.clone(), folder.clone());
    let (target, into, this) = (folder.clone(), folder.clone(), cx.weak_entity());
    line.take_files(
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
}

fn trash(line: Stateful<Div>, cx: &Context<PlacesView>) -> Stateful<Div> {
    let this = cx.weak_entity();
    // What another app holds is only lent.
    line.take_files(
        |held, _| matches!(held, Held::Own(_)),
        move |files, _, cx| {
            let _ = this.update(cx, |_, cx| cx.emit(PlaceEvent::FilesThrownAway(files)));
        },
    )
    .on_click(cx.listener(|_, _, _, cx| cx.emit(PlaceEvent::TrashWanted)))
}

/// Can be dragged to another place among the pinned ones, and taken away.
fn pinned(
    line: Stateful<Div>,
    folder: &AbsPath,
    name: SharedString,
    cx: &Context<PlacesView>,
) -> Stateful<Div> {
    let (below, unwanted) = (folder.clone(), folder.clone());
    let dragged = DraggedPin {
        folder: folder.clone(),
        name,
    };
    let remove = Button::new("unpin")
        .ghost()
        .xsmall()
        .icon(IconName::X)
        .tooltip("Unpin")
        .on_click(cx.listener(move |view, _, _, cx| {
            // Not a click on the place.
            cx.stop_propagation();
            view.toggle_pin(&unwanted, cx);
        }));
    let remove = div()
        .absolute()
        .top_0()
        .bottom_0()
        .right(space::TIGHT)
        .flex()
        .items_center()
        .invisible()
        .group_hover("pin", Styled::visible)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(remove);
    line.relative()
        .group("pin")
        .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
        // All pins are equally high, so the one that made room is never below
        // the pointer afterwards, and nothing flickers.
        .on_drag_move(
            cx.listener(move |view, event: &DragMoveEvent<DraggedPin>, _, cx| {
                if event.bounds.contains(&event.event.position) {
                    let folder = event.drag(cx).folder.clone();
                    if view.board.pins.move_to(&folder, &below) {
                        view.pins_changed(cx);
                    }
                }
            }),
        )
        .child(remove)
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
