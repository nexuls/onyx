//! Draws the lines of the list that are in sight.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Axis, ClickEvent, Context, Div, ElementId, FontWeight, Hsla, Role,
    SharedString, Window, div, linear_color_stop, linear_gradient, uniform_list,
};
use onyx_git::{Area, Changed, Extent, RepoPath};
use onyx_ui::components::{Available as _, Room, icon_button};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, scroll_fade};

use super::{FileList, FileListEvent, Line, Purpose};
use crate::actions::{
    DiscardEntry, FILES, FirstEntry, LastEntry, NextEntry, OpenEntry, PageDown, PageUp,
    PreviousEntry, StageEntry,
};
use crate::letter::letter;
use crate::{Choice, words};

impl Render for FileList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        let surface = self.ground.color(&cx.strata().palette()).hsla();
        let scroll = self.scroll.0.borrow().base_handle.clone();
        let draw = cx.processor(move |list, range, _, cx| list.draw_lines(range, focused, cx));
        let lines = uniform_list("files", self.lines.len(), draw).track_scroll(&self.scroll);
        let page = {
            let height = scroll.bounds().size.height;
            #[expect(clippy::cast_possible_truncation, reason = "no screen is that high")]
            let rows = (height / self.ground.row(cx)) as isize;
            (rows - 1).max(1)
        };
        div()
            .id("file-list")
            .role(Role::ListBox)
            .aria_label("Changed files")
            .aria_size_of_set(self.files.len())
            .key_context(FILES)
            .track_focus(&self.focus)
            .test_support()
            .on_action(cx.listener(|list, _: &PreviousEntry, _, cx| list.step(-1, cx)))
            .on_action(cx.listener(|list, _: &NextEntry, _, cx| list.step(1, cx)))
            .on_action(cx.listener(|list, _: &FirstEntry, _, cx| list.step(isize::MIN, cx)))
            .on_action(cx.listener(|list, _: &LastEntry, _, cx| list.step(isize::MAX, cx)))
            .on_action(cx.listener(move |list, _: &PageUp, _, cx| list.step(-page, cx)))
            .on_action(cx.listener(move |list, _: &PageDown, _, cx| list.step(page, cx)))
            .on_action(cx.listener(|list, _: &OpenEntry, _, cx| list.enter(cx)))
            .on_action(cx.listener(|list, _: &StageEntry, _, cx| list.stage_chosen(cx)))
            .on_action(cx.listener(|list, _: &DiscardEntry, _, cx| list.discard_chosen(cx)))
            .relative()
            .size_full()
            .px(space::SMALL)
            .child(lines.size_full())
            .child(scroll_fade(&scroll, Axis::Vertical, surface))
            .vertical_scrollbar(&scroll)
    }
}

impl FileList {
    fn draw_lines(
        &self,
        range: Range<usize>,
        focused: bool,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let lines = range.filter_map(|place| {
            // The list may have changed since it was measured.
            Some(match self.lines.get(place)? {
                Line::Heading(area, count) => self.draw_heading(*area, *count, cx),
                Line::File(file) => self.draw_file(*file, self.files.get(*file)?, focused, cx),
            })
        });
        lines.collect()
    }

    fn draw_file(
        &self,
        place: usize,
        file: &Changed,
        focused: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let palette = cx.strata().palette();
        let key = (file.area, file.path.clone());
        let chosen = self.chosen.as_ref() == Some(&key);
        let ground = if chosen {
            palette.selection
        } else {
            self.ground.color(&palette)
        };
        let hover = self.ground.hover(&palette);
        let (ink, letter) = letter(file.mark, ground, cx);
        let (folder, name) = words::folder_and_name(&file.path);
        let name = match file.extent {
            Extent::Folder => format!("{name}/"),
            Extent::File | Extent::Lines(_) => name,
        };
        let staging = self.stages(file).then(|| {
            let words = match file.area {
                Area::Staged => format!("Take {name} back"),
                Area::Files | Area::Commit => format!("Stage {name}"),
            };
            let path = Some(file.path.clone());
            let stage = staging_button(("stage", place).into(), file.area, words.into(), path, cx);
            let discard = self.discards(file).then(|| {
                let words = format!("Discard the changes of {name}");
                let path = Some(file.path.clone());
                discard_button(("discard", place).into(), words.into(), path, cx)
            });
            // In the sidebar the color below the pointer lets the ground through.
            let ground = ground.hsla();
            let below = if chosen { ground } else { ground.blend(hover) };
            over_the_name(below, div().flex().children(discard).child(stage))
        });
        let outline = (chosen && focused).then(|| {
            let outline = div().absolute().inset_0().rounded(radius::CONTROL);
            outline.border_1().border_color(palette.accent.hsla())
        });
        div()
            .id(("file", place))
            .role(Role::ListBoxOption)
            .aria_label(words::changed(file))
            .aria_selected(chosen)
            .aria_position_in_set(place + 1)
            .test_support()
            .relative()
            .h(self.ground.row(cx))
            .w_full()
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .rounded(radius::CONTROL)
            .cursor_pointer()
            .group("file")
            .map(|row| self.ground.text(row))
            .map(|row| {
                if chosen {
                    row.bg(ground.hsla())
                } else {
                    row.hover(|row| row.bg(hover))
                }
            })
            .on_click(cx.listener(move |list, click: &ClickEvent, window, cx| {
                window.focus(&list.focus, cx);
                list.choose(Some(key.clone()), cx);
                cx.emit(FileListEvent::Chosen(key.clone(), Choice::of(click)));
            }))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(name_and_folder(name, folder, ink, cx))
                    .children(staging),
            )
            .child(letter)
            .children(outline)
            .into_any_element()
    }

    fn draw_heading(&self, area: Area, count: usize, cx: &Context<Self>) -> AnyElement {
        let title = match area {
            Area::Commit => "Files",
            Area::Staged => "Staged",
            Area::Files => "Changes",
        };
        let muted = cx.strata().palette().muted.hsla();
        let all = (self.purpose == Purpose::Stage).then(|| {
            let words = match area {
                Area::Staged => "Take all back",
                Area::Files | Area::Commit => "Stage all",
            };
            let id = ("stage-all", area as usize).into();
            let any = self.acts_on_all(area);
            let stage = staging_button(id, area, words.into(), None, cx).available(any);
            let discard = (area == Area::Files).then(|| {
                let words = "Discard all changes".into();
                discard_button("discard-all".into(), words, None, cx).available(any)
            });
            div().flex().children(discard).child(stage)
        });
        div()
            .id(title)
            .role(Role::Heading)
            .aria_label(format!("{title}, {count}"))
            .test_support()
            .h(self.ground.row(cx))
            .w_full()
            .pl(space::SMALL)
            // The sign stands above the letters of the files.
            .pr(space::TIGHT)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .text_size(text::SMALL)
            .text_color(muted)
            .child(div().font_weight(FontWeight::MEDIUM).child(title))
            .child(div().flex_1().child(count.to_string()))
            .children(all)
            .into_any_element()
    }
}

/// The folder is cut off before the name is.
fn name_and_folder(name: String, folder: String, ink: Hsla, cx: &App) -> Div {
    let name = div().flex_none().max_w_full().truncate().child(name);
    let folder = div().min_w_0().truncate().child(folder);
    let muted = cx.strata().palette().muted.hsla();
    let line = div().w_full().flex().items_baseline().gap(space::SMALL);
    line.child(name.text_color(ink))
        .child(folder.text_size(text::SMALL).text_color(muted))
}

/// Shows the buttons of a file on the end of its name while the pointer is on the row. The
/// name has the whole width otherwise, and does not move when they come. `ground` is the
/// color of the row then, which hides what is below them.
fn over_the_name(ground: Hsla, buttons: Div) -> Div {
    let from = linear_color_stop(ground.opacity(0.0), 0.0);
    let shade = linear_gradient(90.0, from, linear_color_stop(ground, 1.0));
    div()
        .absolute()
        .right_0()
        .top_0()
        .h_full()
        .flex()
        .opacity(0.0)
        .group_hover("file", |place| place.opacity(1.0))
        .child(div().w(space::LARGE).h_full().bg(shade))
        .child(buttons.h_full().items_center().bg(ground))
}

/// A plus where something can be staged, and a minus where it can be taken back.
fn staging_button(
    id: ElementId,
    area: Area,
    words: SharedString,
    path: Option<RepoPath>,
    cx: &Context<FileList>,
) -> Button {
    let icon = match area {
        Area::Staged => IconName::Minus,
        Area::Files | Area::Commit => IconName::Plus,
    };
    let button = icon_button(id, icon, Room::Row);
    let button = button.tooltip(words.clone()).accessibility_label(words);
    // A click here says nothing about the file otherwise.
    button.on_click(cx.listener(move |_, _, _, cx| {
        cx.stop_propagation();
        cx.emit(FileListEvent::StagingWanted(area, path.clone()));
    }))
}

/// What it throws away goes to the trash, so it does not look dangerous.
fn discard_button(
    id: ElementId,
    words: SharedString,
    path: Option<RepoPath>,
    cx: &Context<FileList>,
) -> Button {
    let button = icon_button(id, IconName::Undo2, Room::Row);
    let button = button.tooltip(words.clone()).accessibility_label(words);
    button.on_click(cx.listener(move |_, _, _, cx| {
        cx.stop_propagation();
        cx.emit(FileListEvent::DiscardWanted(path.clone()));
    }))
}
