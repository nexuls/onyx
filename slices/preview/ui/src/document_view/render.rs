//! Puts the panel, the pages and the bar together, and hears the keys and the hand.

use gpui_kit::base::{Scrollbar, TestSupportExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, Entity, MouseButton, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels,
    Role, Window, canvas, div, px,
};
use onyx_preview::{Deck, Layout};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::DocumentView;
use super::find::Towards;
use crate::actions::{
    ChooseAll, CloseField, CopyChosen, DOCUMENT, FindInDocument, FindNext, FindPrevious, FirstPage,
    GoToPage, LastPage, PageLeft, PageRight, ScreenDown, ScreenUp, ScrollDown, ScrollUp,
    ShowAllPages, ShowOnePage, ShowRealSize, ShowTwoPages, ShowWhole, TYPING_IN_DOCUMENT,
    TogglePages, ZoomIn, ZoomOut,
};
use crate::presenting::commands::Present;
use crate::sheets::Wish;

impl Render for DocumentView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(speaker) = self.speaker() {
            // Nothing of the document hears keys meanwhile.
            return div().size_full().child(speaker.clone()).into_any_element();
        }
        // The window may have moved to another screen.
        self.density = window.scale_factor();
        self.prepare(cx);
        let context = if self.is_typing(window, cx) {
            TYPING_IN_DOCUMENT
        } else {
            DOCUMENT
        };
        let panel = self.panel.map(|panel| self.side(panel, cx));
        let find = self.find.as_ref().map(|find| self.find_row(find, cx));
        let view = div()
            .id("document")
            .role(Role::Document)
            .aria_label("Document")
            .key_context(context)
            .track_focus(&self.focus)
            .test_support()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(measure(cx, |view, bounds, _| {
                let is_new = view.whole != bounds.size;
                view.whole = bounds.size;
                is_new
            }))
            .child(self.bar(cx))
            .children(find)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .children(panel)
                    .child(self.area(cx)),
            );
        Self::with_commands(view, cx)
            // Elsewhere the key is free for others.
            .when(self.is_in_tab, |view| {
                view.on_action(
                    cx.listener(|view, _: &Present, window, cx| view.present(window, cx)),
                )
            })
            .into_any_element()
    }
}

impl DocumentView {
    /// Asks for what is in sight and beside it, and forgets the rest.
    fn prepare(&mut self, cx: &mut Context<Self>) {
        if self.room.height <= px(0.0) {
            return;
        }
        let visible = self.visible();
        let beside = if self.layout == Layout::Two { 2 } else { 1 };
        let near = visible.start.saturating_sub(beside)..=visible.end + beside - 1;
        let scale = self.shelf.scale() * self.density;
        let deck = Deck::from(&self.document);
        // What is in sight comes first.
        let beside = near.clone().filter(|page| !visible.contains(page));
        for page in visible.clone().chain(beside) {
            let seen = self.seen(page);
            let wish = Wish { page, scale, seen };
            self.pages
                .draw(&deck, wish, |view: &mut Self| &mut view.pages, cx);
        }
        self.pages.keep(&near, cx);
        for page in visible {
            // Those that only fly by are not worth it.
            if self.pages.is_settled(page) {
                self.read_words(page, cx);
            }
        }
        self.forget_words();
    }

    fn area(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let surface = palette.base.hsla();
        let (width, height) = self.shelf.size();
        let pages: Vec<_> = self.visible().map(|page| self.page(page, cx)).collect();
        let sheet = div()
            .id("sheet")
            .relative()
            .w(px(width))
            .h(px(height))
            .min_h_full()
            .cursor(self.cursor())
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_move(cx.listener(|view, event, _, cx| view.hover(event, cx)))
            .on_scroll(cx.listener(Self::wheel))
            .on_pinch(cx.listener(|view, event: &PinchEvent, _, cx| {
                view.pinch(1.0 + event.delta, event.position, cx);
                cx.stop_propagation();
            }))
            .children(pages)
            .when(self.held.is_some(), |sheet| {
                sheet.child(follow(&cx.entity()))
            });
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(surface)
            .child(
                div()
                    .id("pages")
                    .size_full()
                    .overflow_scroll()
                    .track_scroll(&self.scroll)
                    .child(sheet),
            )
            .child(measure(cx, |view, bounds, cx| {
                let is_new = view.room != bounds.size;
                view.fit(bounds.size, cx);
                is_new
            }))
            // No fade at the edges, as elsewhere: over white paper it looks like dirt.
            .child(Scrollbar::new(&self.scroll))
    }

    fn with_commands<E: InteractiveElement>(view: E, cx: &Context<Self>) -> E {
        macro_rules! commands {
            ($view:expr, $($action:ident => $does:expr;)*) => {
                $view$(.on_action(cx.listener(|view, _: &$action, _, cx| {
                    let does: fn(&mut Self, &mut Context<Self>) = $does;
                    does(view, cx);
                })))*
            };
        }
        commands!(view,
            ZoomIn => Self::zoom_in;
            ZoomOut => Self::zoom_out;
            ShowWhole => Self::change_fit;
            ShowRealSize => Self::show_real_size;
            ScrollDown => Self::step_down;
            ScrollUp => Self::step_up;
            ScreenDown => Self::screen_down;
            ScreenUp => Self::screen_up;
            PageRight => Self::right;
            PageLeft => Self::left;
            FirstPage => Self::first_page;
            LastPage => Self::last_page;
            ShowAllPages => |view, cx| view.choose_layout(Layout::All, cx);
            ShowOnePage => |view, cx| view.choose_layout(Layout::One, cx);
            ShowTwoPages => |view, cx| view.choose_layout(Layout::Two, cx);
            TogglePages => Self::toggle_panel;
            CopyChosen => Self::copy;
            ChooseAll => Self::choose_all;
            FindNext => |view, cx| view.find_next(Towards::End, cx);
            FindPrevious => |view, cx| view.find_next(Towards::Start, cx);
        )
        .on_action(cx.listener(|view, _: &FindInDocument, window, cx| view.open_find(window, cx)))
        .on_action(cx.listener(|view, _: &GoToPage, window, cx| view.ask_for_page(window, cx)))
        .on_action(cx.listener(|view, _: &CloseField, window, cx| view.close_field(window, cx)))
    }
}

/// Remembers how much room there is. `take` says whether that has changed.
fn measure(
    cx: &Context<DocumentView>,
    take: fn(&mut DocumentView, Bounds<Pixels>, &mut Context<DocumentView>) -> bool,
) -> impl IntoElement + use<> {
    let this = cx.entity();
    canvas(
        move |bounds, window, cx: &mut App| {
            this.update(cx, |view, cx| {
                if take(view, bounds, cx) {
                    // What is around this has been drawn already.
                    cx.on_next_frame(window, |_, _, cx| cx.notify());
                }
            });
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_full()
}

/// The hand may leave the pages while it chooses.
fn follow(this: &Entity<DocumentView>) -> impl IntoElement + use<> {
    let (pulled, let_go) = (this.downgrade(), this.downgrade());
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase.capture() {
                    let _ = pulled.update(cx, |view, cx| view.pull(event, cx));
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase.capture() {
                    let _ = let_go.update(cx, DocumentView::let_go);
                }
            });
        },
    )
    .absolute()
    .size_0()
}
