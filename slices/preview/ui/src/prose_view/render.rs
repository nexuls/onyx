//! Draws the text, and hears the keys.

use std::sync::Arc;

use gpui_kit::base::{TestSupportExt as _, TextView};
use gpui_kit::component::text::{MarkdownExtensions, SelectionFormat, TextViewState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, ImageSource, Role, SharedString, Window, div};
use onyx_ui::page::{column, style};
use onyx_ui::tokens::text;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::find::Towards;
use super::{Move, ProseView, STEP, pictures};
use crate::actions::{
    ChooseAll, CloseField, CopyChosen, FindInDocument, FindNext, FindPrevious, FirstPage, LastPage,
    PROSE, ScreenDown, ScreenUp, ScrollDown, ScrollUp, TYPING_IN_PROSE,
};

impl Render for ProseView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let context = if self.is_typing(window, cx) {
            TYPING_IN_PROSE
        } else {
            PROSE
        };
        let view = div()
            .id("prose")
            .role(Role::Document)
            .aria_label("Text of the document")
            .key_context(context)
            .track_focus(&self.focus)
            .test_support()
            .size_full()
            .flex()
            .flex_col()
            .child(self.bar(cx))
            .children(self.find.as_ref().map(|find| self.find_row(find, cx)))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(self.text(cx))
                    .children(self.note(cx).map(|words| {
                        let words = div()
                            .id("note")
                            .role(Role::Status)
                            .aria_label(words)
                            .test_support()
                            .child(words);
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(text::SMALL)
                            .text_color(cx.strata().palette().muted.hsla())
                            .child(words)
                    })),
            );
        Self::with_commands(view, cx)
    }
}

impl ProseView {
    fn text(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (images, links, this) = (cx.weak_entity(), cx.weak_entity(), cx.weak_entity());
        let text = TextView::new(&self.page)
            .scrollable(true)
            .selectable(true)
            // Nobody has seen the Markdown, so nobody wants to have it.
            .selection_format(SelectionFormat::Plain)
            .style(style(cx))
            .markdown_extensions(MarkdownExtensions::default().plugin(self.end.clone()))
            .link_tooltip(|address, window, cx| Tooltip::new(address.clone()).build(window, cx))
            .image_source(move |address| {
                let (view, address) = (images.clone(), SharedString::from(address.to_string()));
                ImageSource::Custom(Arc::new(move |_, cx| {
                    let drawn = view.update(cx, |view, cx| view.picture(&address, cx));
                    drawn.unwrap_or_else(|_| Some(Err(pictures::missing())))
                }))
            })
            .on_link_click(move |target, _, _, cx| {
                // Fails only when the text was closed, here and below.
                let _ = links.update(cx, |view, cx| view.follow(target, cx));
            });
        let is_outdated = self.find.as_ref().is_some_and(|find| find.is_outdated);
        let laid = move |page: &Entity<TextViewState>, cx: &mut App| {
            if is_outdated && !page.read(cx).is_parsing() {
                let this = this.clone();
                cx.defer(move |cx| drop(this.update(cx, Self::search_again)));
            }
        };
        column(text, self.page.clone(), self.end.clone(), laid, cx)
    }

    fn with_commands<E: InteractiveElement>(view: E, cx: &mut Context<Self>) -> E {
        macro_rules! moves {
            ($view:expr, $($action:ident => $way:expr;)*) => {
                $view$(.on_action(cx.listener(|view, _: &$action, _, cx| view.scroll($way, cx))))*
            };
        }
        let view = moves!(view,
            ScrollDown => Move::By(STEP);
            ScrollUp => Move::By(-STEP);
            ScreenDown => Move::Screens(1.0);
            ScreenUp => Move::Screens(-1.0);
            FirstPage => Move::ToStart;
            LastPage => Move::ToEnd;
        );
        view.on_action(cx.listener(|view, _: &FindInDocument, window, cx| {
            view.open_find(window, cx);
        }))
        .on_action(cx.listener(|view, _: &CloseField, window, cx| view.close_find(window, cx)))
        .on_action(cx.listener(|view, _: &FindNext, _, cx| view.find_next(Towards::End, cx)))
        .on_action(cx.listener(|view, _: &FindPrevious, _, cx| {
            view.find_next(Towards::Start, cx);
        }))
        .on_action(cx.listener(|view, _: &CopyChosen, _, cx| view.copy(cx)))
        .on_action(cx.listener(|view, _: &ChooseAll, _, cx| view.choose_all(cx)))
    }
}
