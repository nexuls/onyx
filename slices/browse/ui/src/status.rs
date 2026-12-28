//! What is shown in place of a list: loading, empty, or an error with what can be done
//! about it (BRW-10).

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, SharedString, div, px};
use onyx_browse::FolderError;
use onyx_core::AbsPath;
use onyx_ui::components::{Loader, Room, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::{BrowseView, words};

/// Fades in by itself, so quick folders never show it.
pub(crate) fn loading(folder: &AbsPath) -> AnyElement {
    let loader = Loader::new(folder.as_path().display().to_string());
    let loader = loader.words("Opening the folder…");
    div().flex_1().min_h_0().child(loader).into_any_element()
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
            word_button("show-hidden", "Show hidden files", Room::Open)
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
                    word_button("go-up", "Go up", Room::Open)
                        .on_click(cx.listener(|view, _, _, cx| view.go_up(cx))),
                )
                .child(
                    word_button("try-again", "Try again", Room::Open)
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
