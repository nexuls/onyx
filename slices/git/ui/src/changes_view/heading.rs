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
use onyx_git::{Columns, Details, DiffOf, Looks};
use onyx_ui::components::Segments;
use onyx_ui::tokens::{space, text};
use onyx_ui::{
    ActiveSettings as _, ActiveStrata as _, ToHsla as _, change_settings, date_in_words,
};

use super::{ChangesView, Layout};
use crate::faces::{Somebody, face};
use crate::numbers::Numbers;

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
        let facts = self.details.as_ref().map(|details| self.facts(details, cx));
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
                    .child(Self::layout(cx)),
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
            .child(Self::layout(cx))
            .into_any_element()
    }

    fn layout(cx: &Context<Self>) -> impl IntoElement + use<> {
        let options = [(Columns::One, "One column"), (Columns::Two, "Side by side")];
        let chosen = cx.settings::<Looks>().columns;
        Segments::new("Layout", chosen, options, move |columns, _, cx| {
            change_settings::<Looks>(cx, |looks| looks.columns = columns);
        })
    }

    /// Who made a commit, when, who committed it if that was somebody else, and its number.
    fn facts(&self, details: &Details, cx: &Context<Self>) -> Vec<AnyElement> {
        let commit = &details.commit;
        let author = Somebody {
            name: &commit.author,
            email: &commit.email,
            commit: Some(&commit.id),
        };
        let author = self.somebody("author", "", author, cx);
        let committer = details.committer.as_ref().map(|committer| {
            let who = Somebody {
                name: &committer.name,
                email: &committer.email,
                // They are not its author, by whom the site finds people.
                commit: None,
            };
            self.somebody("committer", "Committed by ", who, cx)
        });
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
        let mut facts = vec![author, date.into_any_element()];
        facts.extend(committer);
        facts.push(id.into_any_element());
        facts
    }

    /// Somebody with their picture. The address comes below the pointer.
    fn somebody(
        &self,
        id: &'static str,
        before: &'static str,
        who: Somebody<'_>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let source = self.source.as_ref();
        let repository = source.map(|source| source.model.read(cx).repository());
        let words = match who.email {
            "" => format!("{before}{}", who.name),
            email => format!("{before}{} <{email}>", who.name),
        };
        let words = SharedString::from(words);
        div()
            .id(id)
            .role(Role::Label)
            .aria_label(words.clone())
            .test_support()
            .flex()
            .items_center()
            .gap(px(6.0))
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(words.clone()).build(window, cx)
            })
            .child(face(repository, who, px(18.0), cx))
            .child(format!("{before}{}", who.name))
            .into_any_element()
    }

    /// How many files and lines have changed. Nothing until that is known.
    fn numbers(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let numbers = Numbers::of(self.diff.read(cx).changed())?;
        Some(numbers.draw(cx.strata().palette().sheet, cx))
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
