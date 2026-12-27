//! What Onyx reads itself can also be shown as the pages that `LibreOffice` makes of it.
//! They have a way back above them.

use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, div};
use onyx_core::{AbsPath, Category};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{bar, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{GlanceView, Shown};

/// The file that the user wants to see as pages.
pub(super) struct Printed {
    pub(super) path: AbsPath,
    way_back: &'static str,
}

impl GlanceView {
    pub(crate) fn show_table_as_pages(&mut self, path: AbsPath, cx: &mut Context<Self>) {
        self.show_as_pages(path, "Show as a table", cx);
    }

    pub(crate) fn show_prose_as_pages(&mut self, path: AbsPath, cx: &mut Context<Self>) {
        self.show_as_pages(path, "Show as a text", cx);
    }

    fn show_as_pages(&mut self, path: AbsPath, way_back: &'static str, cx: &mut Context<Self>) {
        self.as_pages = Some(Printed {
            path: path.clone(),
            way_back,
        });
        self.show(path, Category::Document, cx);
    }

    pub(super) fn is_wanted_as_pages(&self, path: &AbsPath) -> bool {
        let wanted = self.as_pages.as_ref();
        wanted.is_some_and(|wanted| wanted.path == *path)
    }

    pub(super) fn show_itself(&mut self, cx: &mut Context<Self>) {
        if let Some(printed) = self.as_pages.take() {
            self.show(printed.path, Category::Document, cx);
        }
    }

    /// Stands above the pages, as a way back.
    fn way_back(&self, cx: &Context<Self>) -> Option<Div> {
        let is_page = matches!(self.shown, Shown::Document(_) | Shown::Office(_));
        let printed = self.as_pages.as_ref().filter(|_| is_page)?;
        let palette = cx.strata().palette();
        let back = word_button("way-back", printed.way_back, Room::Row)
            .ghost()
            .on_click(cx.listener(|view, _, _, cx| view.show_itself(cx)));
        Some(
            div()
                .flex_none()
                .h(bar::HEADER)
                .px(space::SMALL)
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(palette.hairline.hsla())
                .text_size(text::SMALL)
                .text_color(palette.muted.hsla())
                .child("As it would be printed")
                .child(back),
        )
    }

    /// Below the way back, if there is one.
    pub(super) fn with_way_back(&self, content: AnyElement, cx: &Context<Self>) -> AnyElement {
        match self.way_back(cx) {
            Some(back) => div()
                .size_full()
                .flex()
                .flex_col()
                .child(back)
                .child(div().flex_1().min_h_0().child(content))
                .into_any_element(),
            None => content,
        }
    }
}
