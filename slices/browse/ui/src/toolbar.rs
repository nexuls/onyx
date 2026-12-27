//! The row above the list: back, forward, up, the path, and view options.

use gpui_kit::assets::IconName;
use gpui_kit::component::Selectable as _;
use gpui_kit::prelude::*;
use gpui_kit::{Action, Context, Entity, SharedString, div};
use onyx_ui::Symbol;
use onyx_ui::components::{Available as _, Room, icon_button};
use onyx_ui::tokens::space;

use crate::BrowseView;
use crate::browse_view::Arrangement;
use crate::path_bar::PathBar;

/// What the buttons depend on. Each is independent of the others.
#[allow(clippy::struct_excessive_bools, reason = "one for each button")]
pub(crate) struct Toolbar {
    pub(crate) can_go_back: bool,
    pub(crate) can_go_forward: bool,
    pub(crate) can_go_up: bool,
    pub(crate) shows_hidden: bool,
    pub(crate) filters: bool,
    pub(crate) arrangement: Arrangement,
}

/// A button that the app adds. It sends a command, which the app hears.
pub struct Tool {
    /// How it looks.
    pub icon: Symbol,
    /// What it does, in words.
    pub words: SharedString,
    /// The command.
    pub action: Box<dyn Action>,
    /// Where it is of use.
    pub place: ToolPlace,
    /// Whether what it switches is on. Never for those that switch nothing.
    pub is_on: fn(&BrowseView) -> bool,
}

/// Where a button of the app is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolPlace {
    /// In every folder.
    Everywhere,
    /// Only in folders that are under version control.
    Versioned,
}

pub(crate) fn toolbar(
    toolbar: &Toolbar,
    path_bar: Entity<PathBar>,
    tools: &[&Tool],
    view: &BrowseView,
    cx: &mut Context<BrowseView>,
) -> impl IntoElement + use<> {
    let button = |id: &'static str, icon, tooltip: &'static str| {
        icon_button(id, icon, Room::Bar).tooltip(tooltip)
    };
    let tools = tools.iter().enumerate().map(|(position, tool)| {
        let action = tool.action.boxed_clone();
        icon_button(("app-tool", position), tool.icon, Room::Bar)
            .accessibility_label(tool.words.clone())
            .tooltip_with_action(tool.words.clone(), &*tool.action, None)
            .selected((tool.is_on)(view))
            .on_click(cx.listener(move |view, _, window, cx| {
                window.focus(&view.focus, cx);
                window.dispatch_action(action.boxed_clone(), cx);
            }))
    });
    let tools: Vec<_> = tools.collect();
    div()
        .flex_none()
        .p(space::SMALL)
        .flex()
        .items_center()
        .gap(space::TIGHT)
        .child(
            button("back", IconName::ArrowLeft, "Back")
                .available(toolbar.can_go_back)
                .on_click(cx.listener(|view, _, _, cx| view.go_back(cx))),
        )
        .child(
            button("forward", IconName::ArrowRight, "Forward")
                .available(toolbar.can_go_forward)
                .on_click(cx.listener(|view, _, _, cx| view.go_forward(cx))),
        )
        .child(
            button("up", IconName::ArrowUp, "Up")
                .available(toolbar.can_go_up)
                .on_click(cx.listener(|view, _, _, cx| view.go_up(cx))),
        )
        .child(div().flex_1().min_w_0().child(path_bar))
        .child(
            button("filter", IconName::ListFilter, "Filter")
                .selected(toolbar.filters)
                .on_click(cx.listener(|view, _, window, cx| view.toggle_filter(window, cx))),
        )
        .child(
            button("hidden", IconName::Eye, "Hidden files")
                .selected(toolbar.shows_hidden)
                .on_click(cx.listener(|view, _, _, cx| view.toggle_hidden(cx))),
        )
        .child(match toolbar.arrangement {
            // One button that offers the other arrangement.
            Arrangement::List => button("grid", IconName::LayoutGrid, "Show as grid")
                .on_click(cx.listener(|view, _, _, cx| view.show_grid(cx))),
            Arrangement::Grid(_) => button("list", IconName::List, "Show as list")
                .on_click(cx.listener(|view, _, _, cx| view.show_list(cx))),
        })
        .children(tools)
}
