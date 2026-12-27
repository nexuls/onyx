//! What stands above the text: what is missing, buttons, and the field for finding.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Action, Context, Div, Role, div, px};
use onyx_preview::Pages;
use onyx_ui::components::{Available as _, Room, icon_button};
use onyx_ui::tokens::{bar, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::ProseView;
use super::find::Find;
use crate::GlanceView;
use crate::actions::{CloseField, FindInDocument, FindNext, FindPrevious, PROSE, TYPING_IN_PROSE};

impl ProseView {
    pub(super) fn bar(&self, cx: &Context<Self>) -> Div {
        let words = if self.prose.is_cut() {
            "Only the beginning of the text"
        } else {
            "One long page"
        };
        let as_pages = match self.pages {
            Pages::Kept | Pages::ToMake => {
                let (glance, path) = (self.glance.clone(), self.path.clone());
                let button = icon_button("Show as pages", IconName::FileText, Room::Row)
                    .accessibility_label("Show as pages")
                    .tooltip("Show as pages")
                    .on_click(move |_, _, cx| {
                        let show = |glance: &mut GlanceView, cx: &mut Context<GlanceView>| {
                            glance.show_prose_as_pages(path.clone(), cx);
                        };
                        let _ = glance.update(cx, show);
                    });
                Some(button)
            }
            Pages::NoProgram => None,
        };
        row(cx)
            .child(div().min_w_0().truncate().child(words))
            .child(div().flex_1())
            .child(
                self.button(IconName::Search, "Find", &FindInDocument)
                    .selected(self.find.is_some()),
            )
            .children(as_pages)
    }

    pub(super) fn find_row(&self, find: &Find, cx: &Context<Self>) -> Div {
        let words = find.words(cx);
        let has_hits = find.has_hits();
        let input = Input::new(&find.input)
            .small()
            .aria_label("Find in the text");
        row(cx)
            .child(div().flex_1().min_w_0().max_w(px(320.0)).child(input))
            .child(
                div()
                    .id("found")
                    .role(Role::Status)
                    .aria_label(words.clone())
                    .test_support()
                    .flex_none()
                    .min_w(px(56.0))
                    .child(words),
            )
            .child(
                self.button(IconName::ChevronUp, "Previous place", &FindPrevious)
                    .available(has_hits),
            )
            .child(
                self.button(IconName::ChevronDown, "Next place", &FindNext)
                    .available(has_hits),
            )
            .child(
                icon_button("Close", IconName::X, Room::Row)
                    .accessibility_label("Close")
                    .tooltip_with_action("Close", &CloseField, Some(TYPING_IN_PROSE))
                    .on_click(cx.listener(|view, _, window, cx| view.close_find(window, cx))),
            )
    }

    /// Sends a command to this text, which may not have the keys.
    fn button(
        &self,
        icon: IconName,
        words: &'static str,
        command: &(impl Action + Clone),
    ) -> Button {
        let (sent, focus) = (command.clone(), self.focus.clone());
        icon_button(words, icon, Room::Row)
            .accessibility_label(words)
            .tooltip_with_action(words, command, Some(PROSE))
            .on_click(move |_, window, cx| focus.dispatch_action(&sent, window, cx))
    }
}

fn row(cx: &Context<ProseView>) -> Div {
    let palette = cx.strata().palette();
    div()
        .flex_none()
        .h(bar::HEADER)
        .px(space::SMALL)
        .flex()
        .items_center()
        .gap(space::TIGHT)
        .border_b_1()
        .border_color(palette.hairline.hsla())
        .text_size(text::SMALL)
        .text_color(palette.muted.hsla())
}
