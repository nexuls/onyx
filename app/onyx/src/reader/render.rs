//! Draws the file, and says so if it is changed somewhere else.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Role, Window, div};
use onyx_core::Category;
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::tab;

use super::coming::Next;
use super::{Around, CONTEXT, LeaveText, Reader, ReaderEvent};

impl Render for Reader {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reader = div()
            .id("reader")
            .key_context(CONTEXT)
            .size_full()
            .flex()
            .flex_col()
            .relative()
            // The card with a film goes at once.
            .when(
                self.text().is_some() || self.around == Around::Files,
                |it| {
                    it.on_action(
                        cx.listener(|_, _: &LeaveText, _, cx| cx.emit(ReaderEvent::KeysLeft)),
                    )
                },
            )
            .children(self.coming_film());
        if let Some(film) = self.film() {
            return reader.child(tab::player(film, cx));
        }
        if let Some(archive) = &self.archive {
            return reader.child(archive.view.clone());
        }
        match self.text() {
            // Only a text takes the keys. A click on a picture leaves them with the files.
            Some(text) => reader.track_focus(&self.keys).child(text.clone()),
            None => reader
                .when(self.in_tab, |reader| reader.child(Self::elsewhere(cx)))
                // Nothing can be seen of a song, and here it would say so.
                .when(!(self.in_tab && self.is_song()), |reader| {
                    reader.child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .when(!self.glance.read(cx).fills_all(), |it| it.p(space::MEDIUM))
                            .child(self.glance.clone()),
                    )
                }),
        }
    }
}

impl Reader {
    /// It has to know its room before it can begin, but is not to be seen yet.
    fn coming_film(&self) -> Option<Div> {
        let Next::Film { film, .. } = self.coming.as_ref()? else {
            return None;
        };
        let unseen = div().absolute().inset_0().opacity(0.0);
        Some(unseen.child(film.view.clone()))
    }

    fn is_song(&self) -> bool {
        matches!(self.file, Some((_, Category::Audio)))
    }

    fn elsewhere(cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let show = word_button("show-tab", "Show the tab", Room::Bar);
        div()
            .id("in-a-tab")
            .role(Role::Status)
            .aria_label("This file is open in a tab")
            .test_support()
            .flex_none()
            .px(space::MEDIUM)
            .py(space::TIGHT)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .text_sm()
            .text_color(palette.muted.hsla())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child("This file is open in a tab"),
            )
            .child(show.on_click(cx.listener(|reader, _, window, cx| reader.show_tab(window, cx))))
    }
}
