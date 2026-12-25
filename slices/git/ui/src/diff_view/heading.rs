//! The name of a file above its lines, and what is said if it has none.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, FontWeight, Hsla, Role, SharedString, div, px, transparent_black,
};
use onyx_ui::components::MarkLetter;
use onyx_ui::tokens::{Edited, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::DiffView;
use super::file::{Body, FilePart, lines};
use super::words;
use crate::actions::{FoldFile, OpenFile};

impl DiffView {
    /// The heading of a file. A click folds the file.
    pub(super) fn heading(&self, place: usize, part: &FilePart, cx: &Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        let is_stop = self.stop_at(place);
        let file = &*part.file;
        let counts = file.counts();
        let mark = file.mark(part.area);
        // Not a mark of its own, since a list of files never shows what is gone.
        let gone = palette.readable_on(palette.danger, palette.hover).hsla();
        let color = mark.map_or(gone, |mark| MarkLetter::color(mark, cx));
        let letter = match mark {
            Some(mark) => MarkLetter::new(mark).into_any_element(),
            None => letter_of_deleted(gone),
        };
        let icon = if part.folded {
            IconName::ChevronRight
        } else {
            IconName::ChevronDown
        };
        let number = |count: usize, sign: &str, edited| {
            let color = palette.readable_on(palette.edited(edited), palette.hover);
            let text = format!("{sign}{count}");
            (count > 0).then(|| div().text_color(color.hsla()).child(text))
        };
        let (folder, name) = words::folder_and_name(&file.path);
        let muted = palette.muted.hsla();
        let accent = palette.accent.hsla();
        let edge = div()
            .absolute()
            .bottom(px(-1.0))
            .left(px(-1.0))
            .right(px(-1.0))
            .h(px(1.0));
        div()
            .id("heading")
            .role(Role::Button)
            .aria_label(words::heading(file, part.area))
            .aria_expanded(!part.folded)
            .test_support()
            .tab_index(0)
            .relative()
            .size_full()
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .bg(palette.hover.hsla())
            .border_1()
            .border_color(transparent_black())
            .focus_visible(|heading| heading.border_color(accent))
            .text_sm()
            .cursor_pointer()
            // With the focus, the keys mean this file and not the one at the top.
            .on_action(cx.listener(move |view, _: &FoldFile, _, cx| view.toggle(place, cx)))
            .on_action(
                cx.listener(move |view, _: &OpenFile, _, cx| view.open_file(Some(place), cx)),
            )
            .on_click(cx.listener(move |view, _, _, cx| view.toggle(place, cx)))
            .child(
                Icon::new(icon)
                    .with_size(px(14.0))
                    .flex_none()
                    .text_color(muted),
            )
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .flex_1()
                    .text_color(color)
                    // The name says more than the folder, so it is cut last.
                    .child(div().min_w_0().truncate().text_color(muted).child(folder))
                    .child(div().flex_none().max_w_full().truncate().child(name))
                    .children(words::remark(file, part.area).map(|remark| {
                        let remark = div().min_w_0().truncate().pl(space::SMALL).child(remark);
                        remark.text_color(muted)
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .gap(space::SMALL)
                    .text_xs()
                    .children(number(counts.added, "+", Edited::Added))
                    .children(number(counts.removed, "−", Edited::Removed)),
            )
            .child(letter)
            .child(edge.bg(palette.hairline.hsla()))
            .children(is_stop.then(|| {
                let line = div().absolute().left_0().top(px(6.0)).bottom(px(6.0));
                line.w(px(3.0)).rounded_full().bg(accent)
            }))
            .into_any_element()
    }
}

fn letter_of_deleted(color: Hsla) -> AnyElement {
    let letter = div()
        .flex_none()
        .w(MarkLetter::WIDTH)
        .text_xs()
        .text_center();
    let letter = letter.font_weight(FontWeight::MEDIUM).text_color(color);
    letter.child("D").into_any_element()
}

/// What stands in the place of lines.
pub(super) fn note(place: usize, part: &FilePart, cx: &Context<DiffView>) -> Option<AnyElement> {
    let words: SharedString = match &part.body {
        Body::Lines(_) => return None,
        Body::Note => words::note(&part.file).into(),
        Body::Large(None) => words::large(lines(&part.file)).into(),
        Body::Large(Some(_)) => "Preparing the lines…".into(),
    };
    let button = matches!(part.body, Body::Large(None)).then(|| {
        let button = Button::new("show-large").small().label("Show it");
        button.on_click(cx.listener(move |view, _, _, cx| view.unfold_large(place, cx)))
    });
    let note = div()
        .id("note")
        .role(Role::Note)
        .aria_label(words.clone())
        .test_support()
        .size_full()
        .pl(space::MEDIUM + space::MEDIUM)
        .pr(space::SMALL)
        .flex()
        .items_center()
        .gap(space::MEDIUM)
        .text_sm()
        .text_color(cx.strata().palette().muted.hsla())
        .child(div().min_w_0().truncate().child(words))
        .children(button);
    Some(note.into_any_element())
}
