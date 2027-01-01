//! The quick preview of a dialog (PRV-02, APP-23): a card with the file in question.
//!
//! It is only to look at. Onyx itself lets a text be changed on its card and moves it into a
//! tab before it could get lost, but here are no tabs.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, MouseButton, Subscription, Window, div};
use onyx_browse_ui::BrowseView;
use onyx_preview_ui::{CardBody, GlanceEvent, GlanceView, Step, ViewerEvent, ViewerView};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::page::{Page, in_question};
use super::{CHANGE_IT_IN_ONYX, PickerWindow};
use crate::thumbnails;

/// What is on the card.
pub(super) struct Peek {
    card: Entity<ViewerView>,
    page: Entity<Page>,
    _events: [Subscription; 2],
}

impl PickerWindow {
    /// Shows what is chosen.
    pub(super) fn peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(looked) = in_question(self.files.read(cx)) else {
            return;
        };
        let pictures = thumbnails::model(cx);
        let glance = cx.new(|_| {
            let mut glance = GlanceView::new(pictures);
            glance.make_pages_at_once();
            glance
        });
        let page = cx.new(|cx| {
            let page = Page::new(glance.clone(), cx);
            page.show(&looked, cx);
            page
        });
        let body = CardBody {
            view: page.clone().into(),
            glance: glance.clone(),
            // The card asks the glance itself.
            is_typing: Box::new(|_, _| false),
        };
        let card = cx.new(|cx| ViewerView::card(looked, body, cx));
        card.update(cx, |card, cx| card.focus(window, cx));
        let events = [
            cx.subscribe_in(&card, window, |picker, _, event, window, cx| {
                picker.on_card_event(*event, window, cx);
            }),
            cx.subscribe_in(
                &glance,
                window,
                |picker, _, event, window, cx| match event {
                    GlanceEvent::TextWanted(_) => {
                        picker.stop_peeking(window, cx);
                        picker.tell(CHANGE_IT_IN_ONYX, cx);
                    }
                    // Those are given from tabs only.
                    GlanceEvent::Talk(_) => {}
                },
            ),
        ];
        self.peek = Some(Peek {
            card,
            page,
            _events: events,
        });
        cx.notify();
    }

    /// Something else may be chosen, or the file may be gone.
    pub(super) fn peek_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(peek) = &self.peek else {
            return;
        };
        let Some(looked) = in_question(self.files.read(cx)) else {
            self.stop_peeking(window, cx);
            return;
        };
        peek.page.update(cx, |page, cx| page.show(&looked, cx));
        peek.card.update(cx, |card, cx| card.show(looked, cx));
    }

    /// Puts the card away. Says whether there was one.
    pub(super) fn stop_peeking(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let was_there = self.peek.take().is_some();
        if was_there {
            self.focus_files(window, cx);
            cx.notify();
        }
        was_there
    }

    /// Gives the keys to whatever is in front.
    pub(super) fn focus_front(&self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.peek {
            Some(peek) => peek.card.update(cx, |card, cx| card.focus(window, cx)),
            None => self.focus_files(window, cx),
        }
    }

    fn on_card_event(&mut self, event: ViewerEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            ViewerEvent::StepWanted(step) => self.files.update(cx, |files, cx| match step {
                Step::Next => files.go_by(1, cx),
                Step::Previous => files.go_by(-1, cx),
                Step::Down => files.go_by_lines(1, cx),
                Step::Up => files.go_by_lines(-1, cx),
            }),
            ViewerEvent::OpenWanted => {
                self.stop_peeking(window, cx);
                self.files.update(cx, BrowseView::open_cursor);
            }
            ViewerEvent::Closed => {
                self.stop_peeking(window, cx);
            }
            // Only a tab has these.
            ViewerEvent::FileChanged | ViewerEvent::TextWanted | ViewerEvent::Talk(_) => {}
        }
    }

    /// The card, over everything else.
    pub(super) fn card(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let peek = self.peek.as_ref()?;
        let palette = cx.strata().palette();
        let card = div()
            .size_full()
            .overflow_hidden()
            .rounded(radius::CARD)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.sheet.hsla())
            .shadow_lg()
            // Only a press beside the card closes it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(peek.card.clone());
        let shade = div()
            .id("shade")
            .test_support()
            .absolute()
            .inset_0()
            .p(space::LARGE)
            .bg(gpui_kit::black().opacity(0.4))
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|picker, _, window, cx| {
                    picker.stop_peeking(window, cx);
                }),
            )
            .child(card);
        Some(shade)
    }

    /// The file on the card.
    #[cfg(test)]
    pub(in crate::picker) fn peeked(&self, cx: &gpui_kit::App) -> Option<onyx_core::AbsPath> {
        let peek = self.peek.as_ref()?;
        Some(peek.card.read(cx).path().clone())
    }
}
