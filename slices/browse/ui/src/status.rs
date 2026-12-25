//! What is shown below a list, and in place of it: loading, empty, or an error
//! with what can be done about it (BRW-10).

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Role, SharedString, div, px, relative, transparent_black,
};
use onyx_browse::FolderError;
use onyx_ui::tokens::{bar, radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::{BrowseEvent, BrowseView, words};

/// One line about the folder or the selection, and the branch at its end.
pub(crate) fn footer(
    message: SharedString,
    branch: Option<SharedString>,
    cx: &Context<BrowseView>,
) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let (text, accent) = (palette.text.hsla(), palette.accent.hsla());
    let message = div()
        .id("status")
        .role(Role::Status)
        .aria_label("Status")
        .aria_value(message.clone())
        .test_support()
        .flex_1()
        .min_w_0()
        .truncate()
        .child(message);
    let branch = branch.map(|branch| {
        div()
            .id("branch")
            .role(Role::Button)
            .aria_label("Branch")
            .aria_value(branch.clone())
            .test_support()
            .tab_index(0)
            .cursor_pointer()
            .border_1()
            .border_color(transparent_black())
            .rounded(radius::CONTROL)
            .hover(|branch| branch.text_color(text))
            .focus_visible(|branch| branch.border_color(accent))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(BrowseEvent::BranchPressed)))
            .px(space::TIGHT)
            // A long name leaves room for the message.
            .max_w(relative(0.5))
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .child(Icon::new(IconName::GitBranch).with_size(px(12.0)))
            .child(div().min_w_0().truncate().child(branch))
    });
    div()
        .h(bar::FOOTER)
        .flex_none()
        .px(space::MEDIUM)
        .flex()
        .items_center()
        .gap(space::MEDIUM)
        .text_xs()
        .text_color(palette.muted.hsla())
        .child(message)
        .children(branch)
}

pub(crate) fn loading(cx: &Context<BrowseView>) -> AnyElement {
    message(IconName::LoaderCircle, "Opening the folder…", None, cx).into_any_element()
}

pub(crate) fn empty(filtered: bool, hidden: usize, cx: &mut Context<BrowseView>) -> AnyElement {
    if filtered {
        return message(IconName::ListFilter, "No name matches the filter", None, cx)
            .into_any_element();
    }
    if hidden == 0 {
        return message(IconName::FolderOpen, "This folder is empty", None, cx).into_any_element();
    }
    let items = if hidden == 1 { "item is" } else { "items are" };
    let details = format!("{hidden} {items} hidden.");
    let title = "Nothing to show here";
    message(IconName::EyeOff, title, Some(details.into()), cx)
        .child(
            Button::new("show-hidden")
                .label("Show hidden files")
                .on_click(cx.listener(|view, _, _, cx| view.show_hidden(cx))),
        )
        .into_any_element()
}

pub(crate) fn failed(error: &FolderError, cx: &mut Context<BrowseView>) -> AnyElement {
    let icon = match error {
        FolderError::Missing | FolderError::NotAFolder => IconName::FolderX,
        FolderError::Denied => IconName::Lock,
        FolderError::Io(_) => IconName::TriangleAlert,
    };
    let (title, details) = words::failure(error);
    message(icon, title, Some(details.into()), cx)
        .child(
            div()
                .flex()
                .gap(space::SMALL)
                .child(
                    Button::new("go-up")
                        .label("Go up")
                        .on_click(cx.listener(|view, _, _, cx| view.go_up(cx))),
                )
                .child(
                    Button::new("try-again")
                        .label("Try again")
                        .on_click(cx.listener(|view, _, _, _| view.refresh())),
                ),
        )
        .into_any_element()
}

fn message(
    icon: IconName,
    title: &'static str,
    details: Option<SharedString>,
    cx: &Context<BrowseView>,
) -> Div {
    let palette = cx.strata().palette();
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(space::MEDIUM)
        .p(space::LARGE)
        .text_color(palette.muted.hsla())
        .child(Icon::new(icon).with_size(px(40.0)))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(space::TIGHT)
                .child(div().text_color(palette.text.hsla()).child(title))
                .children(details.map(|details| div().text_sm().text_center().child(details))),
        )
}
