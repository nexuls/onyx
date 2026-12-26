//! What stands above the diff: the message and author of a commit, how much has
//! changed, and the choice between one column and two.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, FontWeight, Role, SharedString, Window, div, px,
};
use jiff::ZonedDateTime;
use onyx_git::{Columns, Counts, Details, DiffOf, Extent};
use onyx_ui::components::Segments;
use onyx_ui::tokens::{Edited, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, date_in_words};

use super::{ChangesView, Layout};
use crate::words;

impl ChangesView {
    pub(super) fn heading(&self, _: &Window, cx: &Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        // Beside something that says what it is, only the numbers are new.
        if matches!(self.layout, Layout::Chosen | Layout::Only(_)) {
            return self.short_heading(cx);
        }
        let title: SharedString = match (&self.of, &self.details) {
            (DiffOf::Current, _) => "Current changes".into(),
            (DiffOf::Commit(_), Some(details)) if details.commit.subject.is_empty() => {
                "No message".into()
            }
            (DiffOf::Commit(_), Some(details)) => details.commit.subject.clone().into(),
            (DiffOf::Commit(id), None) => format!("Commit {}", id.short()).into(),
        };
        let title = div()
            .id("title")
            .role(Role::Heading)
            .aria_label(title.clone())
            .test_support()
            .flex_1()
            .min_w_0()
            .font_weight(FontWeight::MEDIUM)
            .child(title);
        let facts = self
            .details
            .as_ref()
            .map(|details| Self::facts(details, cx));
        let body = self
            .details
            .as_ref()
            .and_then(|details| message(details, cx));
        div()
            .flex_none()
            .px(space::MEDIUM)
            .py(space::SMALL)
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(space::MEDIUM)
                    // In line with the choice beside it.
                    .child(title.pt(px(5.0)))
                    .child(self.layout(cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(space::MEDIUM)
                    .text_sm()
                    .text_color(palette.muted.hsla())
                    .children(facts.into_iter().flatten())
                    .children(self.numbers(cx)),
            )
            .children(body)
            .into_any_element()
    }

    fn short_heading(&self, cx: &Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        div()
            .flex_none()
            .px(space::MEDIUM)
            .py(space::TIGHT)
            .flex()
            .items_center()
            .justify_between()
            .text_sm()
            .text_color(palette.muted.hsla())
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .child(div().children(self.numbers(cx)))
            .child(self.layout(cx))
            .into_any_element()
    }

    fn layout(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let options = [(Columns::One, "One column"), (Columns::Two, "Side by side")];
        let repositories = self.repositories.clone();
        let chosen = repositories.read(cx).looks().columns;
        Segments::new("Layout", chosen, options, move |columns, _, cx| {
            repositories.update(cx, |repositories, cx| {
                let mut looks = repositories.looks();
                looks.columns = columns;
                repositories.set_looks(looks, cx);
            });
        })
    }

    /// Who made a commit, when, and its number.
    fn facts(details: &Details, cx: &Context<Self>) -> [AnyElement; 3] {
        let commit = &details.commit;
        let author = SharedString::from(commit.author.clone());
        let words = match &*details.email {
            "" => author.clone(),
            email => format!("{author} <{email}>").into(),
        };
        let author = div()
            .id("author")
            .role(Role::Label)
            .aria_label(words.clone())
            .test_support()
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(words.clone()).build(window, cx)
            })
            .child(author);
        let date = div().child(date_in_words(commit.time, &ZonedDateTime::now()));
        let whole = commit.id.as_str().to_owned();
        let id = div()
            .id("id")
            .role(Role::Button)
            .aria_label(format!("Copy the number {}", commit.id.short()))
            .test_support()
            .tab_index(0)
            .cursor_pointer()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(text::SMALL)
            .hover(|id| id.text_color(cx.strata().palette().text.hsla()))
            .tooltip(|window, cx| {
                gpui_kit::component::tooltip::Tooltip::new("Copy the whole number")
                    .build(window, cx)
            })
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(whole.clone()));
            })
            .child(commit.id.short().to_owned());
        [
            author.into_any_element(),
            date.into_any_element(),
            id.into_any_element(),
        ]
    }

    /// How many files and lines have changed. Nothing until that is known.
    fn numbers(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let changed = self.diff.read(cx).changed();
        if changed.is_empty() {
            return None;
        }
        let palette = cx.strata().palette();
        let counts = changed.iter().fold(Counts::default(), |sum, file| {
            let counts = match file.extent {
                Extent::Lines(counts) => counts,
                Extent::Folder | Extent::File => Counts::default(),
            };
            Counts {
                added: sum.added + counts.added,
                removed: sum.removed + counts.removed,
            }
        });
        let number = |count: usize, sign: &str, edited| {
            let color = palette.readable_on(palette.edited(edited), palette.sheet);
            let number = div().text_color(color.hsla());
            (count > 0).then(|| number.child(format!("{sign}{count}")))
        };
        let files = words::files(changed.len());
        let numbers = div()
            .id("numbers")
            .role(Role::Status)
            .aria_label(format!("{files}, {}", words::lines(counts)))
            .test_support()
            .flex()
            .gap(space::SMALL)
            .child(files)
            .children(number(counts.added, "+", Edited::Added))
            .children(number(counts.removed, "−", Edited::Removed));
        Some(numbers)
    }
}

/// The rest of the message. A long one scrolls, since the files matter as much.
fn message(details: &Details, cx: &Context<ChangesView>) -> Option<impl IntoElement + use<>> {
    if details.body.is_empty() {
        return None;
    }
    let text = SharedString::from(details.body.clone());
    let message = div()
        .id("commit-message")
        .role(Role::Paragraph)
        .aria_label(text.clone())
        .test_support()
        .max_h(px(140.0))
        .overflow_y_scrollbar()
        .text_sm()
        .font_family(cx.theme().font_family.clone())
        .child(text);
    Some(div().pt(space::TIGHT).child(message))
}
