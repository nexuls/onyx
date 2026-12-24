//! What is being dragged: a tab, or the border between two panes.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{Context, EntityId, IntoElement, Pixels, Render, Window, div, px};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};
use onyx_workbench::SplitId;

use crate::TabLabel;
use crate::tab::{TAB_HEIGHT, face, lifted};

/// A tab on its way to another place.
#[derive(Clone)]
pub(crate) struct DraggedTab {
    /// The view inside. Tabs may open and close during a drag, so a position
    /// could end up at another tab.
    pub(crate) view: EntityId,
    pub(crate) label: TabLabel,
    pub(crate) width: Pixels,
    /// Whether it is drawn as part of a strip, and not under the pointer.
    pub(crate) in_strip: Rc<Cell<bool>>,
}

/// What follows the pointer outside of the strips.
impl Render for DraggedTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.in_strip.get() {
            return div();
        }
        let palette = cx.strata().palette();
        let tab = div()
            .w(self.width)
            .h(TAB_HEIGHT)
            .px(space::MEDIUM - space::TIGHT)
            .flex()
            .items_center()
            .text_sm()
            .text_color(palette.text.hsla())
            .child(face(&self.label, palette.muted.hsla()));
        lifted(tab, &palette)
    }
}

/// The border between two panes on its way. Nothing follows the pointer, since
/// the panes themselves do.
#[derive(Clone, Copy)]
pub(crate) struct DraggedDivider(pub(crate) SplitId);

impl Render for DraggedDivider {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(0.0))
    }
}
