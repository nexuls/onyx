//! [`PlacesView`]: the list of places, with the current one marked.

use std::ops::ControlFlow;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    ClickEvent, Context, ElementId, EventEmitter, Role, SharedString, Stateful, Task, Window, div,
    px,
};
use onyx_core::{AbsPath, Volume};
use onyx_places::Places;
use onyx_ui::components::CapacityBar;
use onyx_ui::tokens::{Vein, radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::wording::{folder_icon, folder_name, volume_icon};

/// The sidebar of a window.
pub struct PlacesView {
    places: Places,
    /// The folder on screen.
    folder: AbsPath,
    #[allow(dead_code, reason = "kept because dropping it ends the task")]
    updates: Task<()>,
}

/// The user picked a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceEvent {
    /// Go there.
    Chosen(AbsPath),
    /// Go there in a new tab.
    NewTabWanted(AbsPath),
}

impl EventEmitter<PlaceEvent> for PlacesView {}

impl PlacesView {
    /// A sidebar without places, until some are shown or followed.
    #[must_use]
    pub fn new(folder: AbsPath) -> Self {
        Self {
            places: Places::default(),
            folder,
            updates: Task::ready(()),
        }
    }

    /// Lists the places of this computer from now on.
    pub fn follow(&mut self, cx: &mut Context<Self>) {
        let (sender, places) = async_channel::bounded(1);
        let followed = onyx_places::follow(move |places| match sender.force_send(places) {
            Ok(_) => ControlFlow::Continue(()),
            // The window is gone.
            Err(_) => ControlFlow::Break(()),
        });
        if let Err(error) = followed {
            log::error!("the sidebar stays empty: {error}");
        }
        self.updates = cx.spawn(async move |view, cx| {
            while let Ok(places) = places.recv().await {
                if view.update(cx, |view, cx| view.show(places, cx)).is_err() {
                    return;
                }
            }
        });
    }

    /// Lists these places.
    pub fn show(&mut self, places: Places, cx: &mut Context<Self>) {
        self.places = places;
        cx.notify();
    }

    /// Marks the place around the folder on screen.
    pub fn set_folder(&mut self, folder: &AbsPath, cx: &mut Context<Self>) {
        if self.folder != *folder {
            self.folder = folder.clone();
            cx.notify();
        }
    }
}

impl Render for PlacesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.strata().palette().muted.hsla();
        let around = self.places.around(&self.folder).cloned();
        let is_current = |folder: &AbsPath| around.as_ref() == Some(folder);
        let folders: Vec<_> = self
            .places
            .folders
            .iter()
            .map(|(kind, folder)| {
                let (icon, name) = (folder_icon(*kind), folder_name(*kind));
                place(folder, icon, name.into(), is_current(folder), cx).test_support()
            })
            .collect();
        let volumes: Vec<_> = self
            .places
            .volumes
            .iter()
            .enumerate()
            .map(|(position, volume)| {
                let name = SharedString::from(&volume.name);
                let current = is_current(&volume.folder);
                place(&volume.folder, volume_icon(volume.kind), name, current, cx)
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

fn place(
    folder: &AbsPath,
    icon: IconName,
    name: SharedString,
    current: bool,
    cx: &Context<PlacesView>,
) -> Stateful<gpui_kit::Div> {
    let palette = cx.strata().palette();
    let hover = palette.hover.hsla();
    let (chosen, wanted) = (folder.clone(), folder.clone());
    div()
        .id(ElementId::from(SharedString::from(
            folder.as_path().display().to_string(),
        )))
        .role(Role::Link)
        .aria_label(name.clone())
        .aria_selected(current)
        .flex_none()
        .px(space::SMALL)
        .py(px(5.0))
        .flex()
        .flex_col()
        .gap(space::TIGHT)
        .rounded(radius::CONTROL)
        .text_sm()
        .text_color(palette.text.hsla())
        .map(|place| {
            if current {
                place.bg(palette.selection.hsla())
            } else {
                place.hover(|place| place.bg(hover))
            }
        })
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
