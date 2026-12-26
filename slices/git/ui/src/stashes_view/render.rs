//! Draws the field, the button and what was put aside.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, ClickEvent, Context, Role, SharedString, Window, div, px, uniform_list,
};
use jiff::ZonedDateTime;
use onyx_git::Stash;
use onyx_ui::components::{Available as _, Room, icon_button, word_button};
use onyx_ui::tokens::{button, radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, date_in_words, scroll_fade};

use super::{StashesEvent, StashesView};
use crate::actions::{GoBack, NextEntry, OpenEntry, PreviousEntry, STASHES};
use crate::choice_row::{ROW, choice_row};
use crate::{Choice, Ground, words};

impl Render for StashesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        div()
            .id("stashes")
            .role(Role::Group)
            .aria_label("Changes put aside")
            .test_support()
            .key_context(STASHES)
            .on_action(cx.listener(|view, _: &PreviousEntry, _, cx| view.step(-1, cx)))
            .on_action(cx.listener(|view, _: &NextEntry, window, cx| {
                // On from the field.
                window.focus(&view.focus, cx);
                view.step(1, cx);
            }))
            .on_action(cx.listener(|view, _: &OpenEntry, _, cx| view.open_chosen(cx)))
            .on_action(cx.listener(|_, _: &GoBack, _, cx| cx.emit(StashesEvent::Left)))
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_color(palette.text.hsla())
            .child(self.header(cx))
            .child(self.body(window, cx))
    }
}

impl StashesView {
    fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let compact = self.ground == Ground::Base;
        let field = Input::new(&self.message)
            .when(compact, |field| field.small().min_h(button::BAR + px(2.0)))
            .map(|field| self.ground.text(field))
            .aria_label("What the changes are");
        let changes = self.changes(cx);
        let words = match changes {
            0 => "Nothing to put aside".into(),
            _ => format!("Put {} aside", words::files(changes)),
        };
        let room = if compact { Room::Row } else { Room::Bar };
        let put_aside = word_button("put-aside", words, room)
            .primary()
            .available(changes > 0)
            .w_full()
            .on_click(cx.listener(|view, _, _, cx| view.put_aside(cx)));
        div()
            .flex_none()
            .px(space::SMALL)
            // The frame of a field with the keys needs a little room.
            .pt(space::TIGHT)
            .pb(space::SMALL)
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .child(field)
            .child(put_aside)
    }

    fn body(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let place = div().flex_1().min_h_0();
        if self.all().is_empty() {
            let words: Option<SharedString> = match &self.stashes {
                None => None,
                Some(Err(words)) => Some(words.clone()),
                Some(Ok(_)) => Some("What you put aside waits here.".into()),
            };
            let words = words.map(|words| {
                let message = div().id("message").role(Role::Status);
                message
                    .aria_label(words.clone())
                    .child(words)
                    .test_support()
            });
            return place
                .p(space::MEDIUM)
                .text_sm()
                .text_center()
                .text_color(cx.strata().palette().muted.hsla())
                .track_focus(&self.focus)
                .children(words)
                .into_any_element();
        }
        let focused = self.focus.is_focused(window);
        let surface = self.ground.color(&cx.strata().palette()).hsla();
        let scroll = self.scroll.0.borrow().base_handle.clone();
        let draw = cx.processor(move |view, range, _, cx| view.draw_rows(range, focused, cx));
        let rows = uniform_list("stash-rows", self.all().len(), draw);
        let list = div()
            .id("stash-list")
            .role(Role::ListBox)
            .aria_label("Changes put aside")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .px(space::SMALL)
            .child(rows.track_scroll(&self.scroll).size_full())
            .child(scroll_fade(&scroll, Axis::Vertical, surface))
            .vertical_scrollbar(&scroll);
        place.child(list).into_any_element()
    }

    fn draw_rows(&self, range: Range<usize>, focused: bool, cx: &Context<Self>) -> Vec<AnyElement> {
        let now = ZonedDateTime::now();
        // The list may have changed since it was measured.
        let rows = range.filter_map(|place| {
            let stash = self.all().get(place)?;
            let date = date_in_words(stash.time, &now).into();
            Some(self.draw_row(place, stash, date, focused, cx))
        });
        rows.collect()
    }

    fn draw_row(
        &self,
        place: usize,
        stash: &Stash,
        date: SharedString,
        focused: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let palette = cx.strata().palette();
        let muted = palette.muted.hsla();
        let chosen = self.chosen.as_ref() == Some(&stash.id);
        let name = SharedString::from(words::stash(stash));
        let title = SharedString::from(words::stash_title(stash));
        let id = stash.id.clone();
        let apply = {
            let (words, id) = (format!("Get {name} back"), id.clone());
            icon_button(("apply", place), IconName::ArchiveRestore, Room::Row)
                .tooltip(words.clone())
                .accessibility_label(words)
                .on_click(cx.listener(move |view, _, _, cx| {
                    cx.stop_propagation();
                    view.apply(id.clone(), cx);
                }))
        };
        let drop = {
            let (words, stash) = (format!("Drop {name}…"), stash.clone());
            icon_button(("drop", place), IconName::Trash, Room::Row)
                .tooltip(words.clone())
                .accessibility_label(words)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(StashesEvent::DropWanted(stash.clone()));
                }))
        };
        let buttons = div().absolute().right_0().top_0().h_full().flex();
        let buttons = buttons.items_center().opacity(0.0);
        let buttons = buttons.child(apply).child(drop);
        let about = div()
            .text_size(text::SMALL)
            .text_color(muted)
            .child(date)
            .group_hover(ROW, |about| about.opacity(0.0));
        let end = div()
            .relative()
            .flex_none()
            .h_full()
            .min_w(button::ROW * 2.0)
            .flex()
            .items_center()
            .justify_end()
            .child(about)
            .child(buttons.group_hover(ROW, |buttons| buttons.opacity(1.0)));
        let outline = (chosen && focused).then(|| {
            let outline = div().absolute().inset_0().rounded(radius::CONTROL);
            outline.border_1().border_color(palette.accent.hsla())
        });
        choice_row(
            ("stash", place).into(),
            name.clone(),
            chosen,
            self.ground,
            cx,
        )
        .test_support()
        .relative()
        .on_click(cx.listener(move |view, click: &ClickEvent, window, cx| {
            window.focus(&view.focus, cx);
            view.choose(id.clone(), Choice::of(click), cx);
        }))
        .child(
            Icon::new(IconName::Archive)
                .with_size(px(14.0))
                .text_color(muted),
        )
        .child(div().flex_1().min_w_0().truncate().child(title))
        .child(end)
        .children(outline)
        .into_any_element()
    }
}
