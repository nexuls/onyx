//! The buttons above the pages, and the field for finding.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Action, Anchor, AnyElement, Context, Div, Role, div, px};
use onyx_preview::{Layout, Zoom};
use onyx_ui::components::{Available as _, Room, icon_button, word_button};
use onyx_ui::tokens::{bar, space, text};
use onyx_ui::{ActiveStrata as _, MenuCommands as _, ToHsla as _};

use super::DocumentView;
use super::find::Find;
use crate::actions::{
    CloseField, DOCUMENT, FindInDocument, FindNext, FindPrevious, GoToPage, ShowAllPages,
    ShowOnePage, ShowRealSize, ShowTwoPages, ShowWhole, TYPING_IN_DOCUMENT, TogglePages, ZoomIn,
    ZoomOut,
};
use crate::presenting::commands::Present;

impl DocumentView {
    pub(super) fn bar(&self, cx: &Context<Self>) -> Div {
        let percent = format!("{:.0}%", self.shelf.percent());
        let (fit, fits) = match self.next_fit() {
            Zoom::Page => (IconName::Maximize, "Fit the whole page"),
            Zoom::Width => (IconName::MoveHorizontal, "Fit the width"),
            Zoom::Usual | Zoom::Scale(_) => (IconName::Shrink, "The usual size"),
        };
        row(cx)
            .child(
                self.button(IconName::PanelLeft, "Pages and outline", &TogglePages)
                    .selected(self.panel.is_some()),
            )
            .child(self.place(cx))
            .child(div().flex_1())
            .child(self.layouts())
            .child(
                self.button(IconName::Search, "Find", &FindInDocument)
                    .selected(self.find.is_some()),
            )
            .child(self.button(IconName::ZoomOut, "Zoom out", &ZoomOut))
            .child(
                word_button("real-size", percent, Room::Row)
                    .ghost()
                    .min_w(px(48.0))
                    .accessibility_label("Show in its real size")
                    .tooltip_with_action("Show in its real size", &ShowRealSize, Some(DOCUMENT))
                    .on_click(cx.listener(|view, _, _, cx| view.show_real_size(cx))),
            )
            .child(self.button(IconName::ZoomIn, "Zoom in", &ZoomIn))
            .child(self.button(fit, fits, &ShowWhole))
            .when(self.is_in_tab, |row| {
                row.child(self.button(IconName::Presentation, "Present", &Present))
            })
    }

    /// Which page it is. A click asks for another one.
    fn place(&self, cx: &Context<Self>) -> AnyElement {
        if let Some(going) = &self.going {
            let input = Input::new(&going.input).xsmall().aria_label("Go to page");
            return div().w(px(72.0)).child(input).into_any_element();
        }
        let pages = self.current_pages();
        let place = if pages.len() > 1 {
            format!("{}–{} / {}", pages.start + 1, pages.end, self.count())
        } else {
            format!("{} / {}", pages.start + 1, self.count())
        };
        word_button("place", place, Room::Row)
            .ghost()
            .accessibility_label("Go to a page")
            .tooltip_with_action("Go to a page", &GoToPage, Some(DOCUMENT))
            .on_click(cx.listener(|view, _, window, cx| view.ask_for_page(window, cx)))
            .into_any_element()
    }

    /// How many pages are shown at once.
    fn layouts(&self) -> impl IntoElement + use<> {
        let options = [
            (Layout::All, IconName::GalleryVertical, "All pages"),
            (Layout::One, IconName::File, "One page"),
            (Layout::Two, IconName::BookOpen, "Two pages"),
        ];
        let (now, document) = (self.layout, self.focus.clone());
        let icon = match now {
            Layout::All => IconName::GalleryVertical,
            Layout::One => IconName::File,
            Layout::Two => IconName::BookOpen,
        };
        icon_button("layout", icon, Room::Row)
            .accessibility_label("Pages at once")
            .tooltip("Pages at once")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let menu = menu.action_context(document.clone());
                options
                    .into_iter()
                    .fold(menu, |menu, (layout, icon, words)| {
                        let is_on = layout == now;
                        match layout {
                            Layout::All => menu.switch(words, icon, is_on, ShowAllPages),
                            Layout::One => menu.switch(words, icon, is_on, ShowOnePage),
                            Layout::Two => menu.switch(words, icon, is_on, ShowTwoPages),
                        }
                    })
            })
    }

    pub(super) fn find_row(&self, find: &Find, cx: &Context<Self>) -> Div {
        let words = find.words(cx);
        let has_hits = find.has_hits();
        let input = Input::new(&find.input)
            .small()
            .aria_label("Find in the document");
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
                    .tooltip_with_action("Close", &CloseField, Some(TYPING_IN_DOCUMENT))
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.going = None;
                        view.close_field(window, cx);
                    })),
            )
    }

    /// Sends a command to this document, which may not have the keys.
    fn button(
        &self,
        icon: IconName,
        words: &'static str,
        command: &(impl Action + Clone),
    ) -> Button {
        let sent = command.clone();
        let document = self.focus.clone();
        icon_button(words, icon, Room::Row)
            .accessibility_label(words)
            .tooltip_with_action(words, command, Some(DOCUMENT))
            .on_click(move |_, window, cx| document.dispatch_action(&sent, window, cx))
    }
}

fn row(cx: &Context<DocumentView>) -> Div {
    div()
        .flex_none()
        .h(bar::HEADER)
        .px(space::SMALL)
        .flex()
        .items_center()
        .gap(space::TIGHT)
        .border_b_1()
        .border_color(cx.strata().palette().hairline.hsla())
        .text_size(text::SMALL)
        .text_color(cx.strata().palette().muted.hsla())
}
