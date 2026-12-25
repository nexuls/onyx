//! One item of the trash as a row: what it was, where, and when it was deleted.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{ClickEvent, Context, ElementId, Pixels, Role, SharedString, div, px};
use jiff::ZonedDateTime;
use onyx_core::AbsPath;
use onyx_trash::TrashEntry;
use onyx_ui::components::FileIcon;
use onyx_ui::tokens::{RowSizes as _, radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _, date_in_words};

use crate::TrashView;

pub(crate) const FOLDER_WIDTH: Pixels = px(240.0);
pub(crate) const DATE_WIDTH: Pixels = px(136.0);

/// What is special about a row.
#[derive(Clone, Copy)]
pub(crate) struct State {
    pub(crate) chosen: bool,
    /// The keys are here, and the user should see it.
    pub(crate) outlined: bool,
    /// There is no room for the folder.
    pub(crate) narrow: bool,
}

pub(crate) fn row(
    view: &TrashView,
    position: usize,
    entry: &TrashEntry,
    state: State,
    now: &ZonedDateTime,
    cx: &Context<TrashView>,
) -> impl IntoElement + use<> {
    let strata = cx.strata();
    let palette = strata.palette();
    let (muted, hover) = (palette.muted.hsla(), palette.hover.hsla());
    let name = SharedString::from(entry.entry.name.display().to_string());
    let folder = entry.item.original().parent();
    let folder = folder.map(|folder| short(&folder, view.home.as_ref()));
    let deleted = entry.deleted.map(|time| date_in_words(time, now));
    let place = entry.item.place().as_path().display().to_string();
    div()
        .id(ElementId::from(SharedString::from(place)))
        .role(Role::Row)
        .aria_label(name.clone())
        .aria_selected(state.chosen)
        .h(strata.density.row_height())
        .w_full()
        .px(space::SMALL)
        .flex()
        .items_center()
        .gap(space::SMALL)
        .rounded(radius::CONTROL)
        // Always there, so that rows do not jump when the cursor moves.
        .border_1()
        .border_color(if state.outlined {
            palette.accent.hsla()
        } else {
            gpui_kit::transparent_black()
        })
        .text_sm()
        .map(|row| {
            if state.chosen {
                row.bg(palette.selection.hsla())
            } else {
                row.hover(|row| row.bg(hover))
            }
        })
        .on_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
            view.focus(window, cx);
            view.click(position, event.modifiers(), cx);
        }))
        .child(FileIcon::new(entry.entry.category).named(name.clone()))
        .child(div().flex_1().min_w_0().truncate().child(name))
        .when(!state.narrow, |row| {
            let column = div().flex_none().w(FOLDER_WIDTH).truncate();
            row.child(column.text_color(muted).children(folder))
        })
        .child(
            div()
                .flex_none()
                .w(DATE_WIDTH)
                .text_right()
                .text_color(muted)
                .children(deleted),
        )
        .test_support()
}

/// A path the way people write it.
fn short(folder: &AbsPath, home: Option<&AbsPath>) -> SharedString {
    let below = home.and_then(|home| folder.as_path().strip_prefix(home.as_path()).ok());
    match below {
        Some(inside) if inside.as_os_str().is_empty() => "Home".into(),
        Some(inside) => inside.display().to_string().into(),
        None => folder.as_path().display().to_string().into(),
    }
}
