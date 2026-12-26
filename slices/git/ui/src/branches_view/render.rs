//! Draws the field and the lines that are in sight.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, Context, FontWeight, Role, SharedString, Window, div, px, uniform_list,
};
use jiff::ZonedDateTime;
use onyx_git::{Branch, Place};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::tokens::{button, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, date_in_words, scroll_fade};

use super::lines::Line;
use super::{BranchesView, Typing};
use crate::Ground;
use crate::actions::{BRANCHES, GoBack, NextEntry, PreviousEntry, RenameEntry};
use crate::choice_row::{ROW, choice_row, heading};

/// What a row shows, whatever it stands for.
struct Row {
    icon: IconName,
    name: SharedString,
    /// What people hear after the name.
    about: &'static str,
    date: Option<SharedString>,
    is_current: bool,
    buttons: Vec<Button>,
}

impl Render for BranchesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        div()
            .id("branches")
            .role(Role::Group)
            .aria_label("Branches")
            .test_support()
            .key_context(BRANCHES)
            .on_action(cx.listener(|view, _: &PreviousEntry, _, cx| view.step(-1, cx)))
            .on_action(cx.listener(|view, _: &NextEntry, _, cx| view.step(1, cx)))
            .on_action(cx.listener(|view, _: &RenameEntry, window, cx| {
                view.rename_chosen(window, cx);
            }))
            .on_action(cx.listener(|view, _: &GoBack, window, cx| view.leave(window, cx)))
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_color(palette.text.hsla())
            .child(self.header(cx))
            .child(self.body(cx))
    }
}

impl BranchesView {
    fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (icon, label) = match self.typing {
            Typing::Search => (IconName::Search, "Find a branch, or name a new one"),
            Typing::Rename(_) => (IconName::Pencil, "New name of the branch"),
        };
        let muted = cx.strata().palette().muted.hsla();
        let compact = self.ground == Ground::Base;
        let field = Input::new(&self.field)
            .when(compact, |field| field.small().min_h(button::BAR + px(2.0)))
            .map(|field| self.ground.text(field))
            .prefix(Icon::new(icon).with_size(px(14.0)).text_color(muted))
            .aria_label(label);
        let hint = match &self.typing {
            Typing::Search => None,
            Typing::Rename(old) if self.new_name(cx).is_none() => {
                Some(format!("“{old}” cannot have this name."))
            }
            Typing::Rename(old) => Some(format!("Enter gives “{old}” this name.")),
        };
        let hint = hint.map(|hint| {
            let hint = div().text_size(text::SMALL).text_color(muted).child(hint);
            hint.px(space::SMALL).pt(space::TIGHT)
        });
        div()
            .flex_none()
            .px(space::SMALL)
            // The frame of a field with the keys needs a little room.
            .pt(space::TIGHT)
            .pb(space::SMALL)
            .child(field)
            .children(hint)
    }

    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        let place = div().flex_1().min_h_0();
        if self.lines.is_empty() {
            let words: Option<SharedString> = match &self.branches {
                None => None,
                Some(Err(words)) => Some(words.clone()),
                Some(Ok(_)) if self.field.read(cx).value().is_empty() => {
                    Some("There is no branch before the first commit.".into())
                }
                Some(Ok(_)) => Some("A branch cannot have this name.".into()),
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
                .children(words)
                .into_any_element();
        }
        let surface = self.ground.color(&cx.strata().palette()).hsla();
        let scroll = self.scroll.0.borrow().base_handle.clone();
        let draw = cx.processor(|view, range, _, cx| view.draw_lines(range, cx));
        let lines = uniform_list("branch-lines", self.lines.len(), draw);
        let list = div()
            .id("branch-list")
            .role(Role::ListBox)
            .aria_label("Branches and tags")
            .relative()
            .size_full()
            .px(space::SMALL)
            .child(lines.track_scroll(&self.scroll).size_full())
            .child(scroll_fade(&scroll, Axis::Vertical, surface))
            .vertical_scrollbar(&scroll);
        place.child(list).into_any_element()
    }

    fn draw_lines(&self, range: Range<usize>, cx: &Context<Self>) -> Vec<AnyElement> {
        let now = ZonedDateTime::now();
        let lines = range.filter_map(|place| {
            let line = self.lines.get(place)?;
            let row = match line {
                Line::Heading(title, count) => {
                    let heading = heading(title, *count, self.ground, cx);
                    return Some(heading.into_any_element());
                }
                Line::New(name) => Row {
                    icon: IconName::Plus,
                    name: format!("Make “{name}”").into(),
                    about: "",
                    date: None,
                    is_current: false,
                    buttons: Vec::new(),
                },
                Line::Branch(branch) => Row {
                    icon: match branch.place {
                        Place::Here => IconName::Check,
                        Place::Free | Place::Elsewhere => IconName::GitBranch,
                    },
                    name: branch.name.to_string().into(),
                    about: match branch.place {
                        Place::Here => ", checked out",
                        Place::Elsewhere => ", used in another folder",
                        Place::Free => "",
                    },
                    date: Some(date_in_words(branch.time, &now).into()),
                    is_current: branch.place == Place::Here,
                    buttons: Self::buttons(place, branch, cx),
                },
                Line::Remote(remote) => Row {
                    icon: IconName::Cloud,
                    name: remote.whole.to_string().into(),
                    about: ", on a server",
                    date: Some(date_in_words(remote.time, &now).into()),
                    is_current: false,
                    buttons: Vec::new(),
                },
                Line::Tag(tag) => Row {
                    icon: IconName::Tag,
                    name: tag.name.to_string().into(),
                    about: ", tag",
                    date: Some(date_in_words(tag.time, &now).into()),
                    is_current: false,
                    buttons: Vec::new(),
                },
            };
            Some(self.draw(place, row, cx))
        });
        lines.collect()
    }

    /// What can be done with a branch besides checking it out.
    fn buttons(place: usize, branch: &Branch, cx: &Context<Self>) -> Vec<Button> {
        let words = format!("Rename {}", branch.name);
        let name = branch.name.clone();
        let rename = icon_button(("rename", place), IconName::Pencil, Room::Row)
            .tooltip(words.clone())
            .accessibility_label(words)
            .on_click(cx.listener(move |view, _, window, cx| {
                cx.stop_propagation();
                view.rename(name.clone(), window, cx);
            }));
        // Git keeps those that are checked out somewhere.
        let delete = (branch.place == Place::Free).then(|| {
            let words = format!("Delete {}", branch.name);
            let branch = branch.clone();
            icon_button(("delete", place), IconName::Trash, Room::Row)
                .tooltip(words.clone())
                .accessibility_label(words)
                .on_click(cx.listener(move |view, _, _, cx| {
                    cx.stop_propagation();
                    view.delete(&branch, cx);
                }))
        });
        std::iter::once(rename).chain(delete).collect()
    }

    fn draw(&self, place: usize, row: Row, cx: &Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        let muted = palette.muted.hsla();
        let chosen = self.typing == Typing::Search && place == self.chosen;
        let renamed = matches!((&self.typing, &self.lines[place]),
            (Typing::Rename(name), Line::Branch(branch)) if *name == branch.name);
        let label = SharedString::from(format!("{}{}", row.name, row.about));
        let ink = if row.is_current {
            palette.accent.hsla()
        } else {
            muted
        };
        // They take the place of the date, so that long names keep theirs.
        let has_buttons = !row.buttons.is_empty();
        let buttons = has_buttons.then(|| {
            let buttons = div().absolute().right_0().top_0().h_full().flex();
            let buttons = buttons.items_center().opacity(0.0).children(row.buttons);
            buttons.group_hover(ROW, |buttons| buttons.opacity(1.0))
        });
        let date = row.date.map(|date| {
            let date = div().text_size(text::SMALL).text_color(muted).child(date);
            date.when(has_buttons, |date| {
                date.group_hover(ROW, |date| date.opacity(0.0))
            })
        });
        let end = div()
            .relative()
            .flex_none()
            .h_full()
            .when(has_buttons, |end| end.min_w(button::ROW * 2.0))
            .flex()
            .items_center()
            .justify_end()
            .children(date)
            .children(buttons);
        choice_row(
            ("branch", place).into(),
            label,
            chosen || renamed,
            self.ground,
            cx,
        )
        .test_support()
        .on_click(cx.listener(move |view, _, _, cx| view.take(place, cx)))
        .child(Icon::new(row.icon).with_size(px(14.0)).text_color(ink))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .when(row.is_current, |name| name.font_weight(FontWeight::MEDIUM))
                .child(row.name),
        )
        .child(end)
        .into_any_element()
    }
}
