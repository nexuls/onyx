//! Draws the bar: a line for the name, and one with everything else.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Enter, Input, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Entity, Role, SharedString, Window, div};
use onyx_core::AbsPath;
use onyx_picker::{Choice, Wanted};
use onyx_ui::components::{Available as _, Room, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{PickerBar, Stage};

impl Render for PickerBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lines: Vec<AnyElement> = match &self.stage {
            Stage::Replacing(path) => vec![self.replacing(path, cx).into_any_element()],
            Stage::NewFolder(new) => {
                vec![naming_folder(&new.input, cx).into_any_element()]
            }
            Stage::Choosing | Stage::Looking(_) => {
                let name = matches!(self.question.wanted, Wanted::NewFile(_));
                let name = name.then(|| self.name_line(cx).into_any_element());
                name.into_iter()
                    .chain([self.last_line(cx).into_any_element()])
                    .collect()
            }
        };
        div()
            .id("picker-bar")
            .role(Role::Form)
            .aria_label("Choice")
            .test_support()
            // The fields have told of it already. Going on, it would become a letter, which
            // replaces what is selected.
            .on_action(|_: &Enter, _, _| {})
            .flex_none()
            .p(space::MEDIUM)
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .text_sm()
            .children(self.problem.clone().map(|problem| {
                div()
                    .id("picker-problem")
                    .role(Role::Alert)
                    .aria_label(problem.clone())
                    .test_support()
                    .text_color(cx.strata().palette().danger.hsla())
                    .child(problem)
            }))
            .children(lines)
    }
}

/// Things beside each other, which go on below if the window is narrow.
fn line() -> Div {
    div().flex().flex_wrap().items_center().gap(space::SMALL)
}

impl PickerBar {
    fn name_line(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let muted = cx.strata().palette().muted.hsla();
        div()
            .flex()
            .items_center()
            .gap(space::MEDIUM)
            .child(div().flex_none().text_color(muted).child("Name"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.name).aria_label("Name")),
            )
    }

    fn last_line(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let saves = !matches!(self.question.wanted, Wanted::Files(_));
        let new_folder = saves.then(|| {
            word_button("new-folder", "New folder", Room::Open)
                .on_click(cx.listener(|bar, _, window, cx| bar.ask_for_folder(window, cx)))
        });
        let choices = self.question.choices.iter().zip(&self.choices);
        let choices = choices
            .enumerate()
            .map(|(position, (choice, now))| extra(position, choice, now, cx));
        let choices: Vec<_> = choices.collect();
        let leave = word_button("leave", "Cancel", Room::Open)
            .on_click(cx.listener(|bar, _, window, cx| bar.leave(window, cx)));
        let accept = word_button("accept", self.accept_label(), Room::Open)
            .primary()
            .available(self.is_enough(cx) && !matches!(self.stage, Stage::Looking(_)))
            .on_click(cx.listener(|bar, _, window, cx| bar.accept(window, cx)));
        line()
            .children(new_folder)
            .children(self.filters(cx))
            .children(choices)
            .child(div().flex_1())
            .child(leave)
            .child(accept)
    }

    /// What the program calls it. A folder is named, since there are two that could be meant.
    fn accept_label(&self) -> SharedString {
        if let Some(label) = self.question.accept.clone() {
            return label.into();
        }
        match &self.question.wanted {
            Wanted::Files(_) => "Open".into(),
            Wanted::NewFile(_) | Wanted::PlaceFor(_) => "Save".into(),
            Wanted::Folders(_) => match (self.picked(true), self.only_folder()) {
                (Some(_), Some(folder)) => {
                    let name = folder.name();
                    let name = name.map(|name| name.display().to_string());
                    format!("Choose “{}”", name.unwrap_or_default()).into()
                }
                (Some(folders), None) => format!("Choose {} folders", folders.count()).into(),
                (None, _) => "Choose this folder".into(),
            },
        }
    }

    /// Which files are shown. There is nothing to choose if the program named only one sort,
    /// but the user should know why others are missing.
    fn filters(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let filters = &self.question.filters;
        let now = self.filter;
        let title = SharedString::from(filters.get(now)?.title.clone());
        if filters.len() == 1 {
            let muted = cx.strata().palette().muted.hsla();
            let only = div().text_color(muted).child(title);
            return Some(only.into_any_element());
        }
        let titles: Vec<_> = filters.iter().map(|it| it.title.clone().into()).collect();
        let bar = cx.entity();
        let menu = one_of("filter", title, titles, Some(now), move |position, cx| {
            bar.update(cx, |bar, cx| bar.choose_filter(position, cx));
        });
        Some(menu.into_any_element())
    }

    fn replacing(&self, path: &AbsPath, cx: &Context<Self>) -> impl IntoElement + use<> {
        let name = path.name().map(|name| name.display().to_string());
        let text = SharedString::from(format!(
            "“{}” is already here. Replace it?",
            name.unwrap_or_default()
        ));
        let keep = word_button("keep", "Keep it", Room::Open)
            .on_click(cx.listener(|bar, _, window, cx| bar.leave(window, cx)));
        let taken = path.clone();
        let replace = word_button("replace", "Replace", Room::Open)
            .danger()
            .on_click(cx.listener(move |bar, _, _, cx| {
                bar.finish(onyx_core::NonEmpty::one(taken.clone()), cx);
            }));
        line()
            .id("replace-question")
            .role(Role::AlertDialog)
            .aria_label(text.clone())
            .test_support()
            .track_focus(&self.focus)
            .child(div().flex_1().min_w_0().child(text))
            .child(keep)
            .child(replace)
    }
}

fn naming_folder(input: &Entity<InputState>, cx: &Context<PickerBar>) -> impl IntoElement + use<> {
    let has_name = !input.read(cx).value().trim().is_empty();
    let leave = word_button("no-folder", "Back", Room::Open)
        .on_click(cx.listener(|bar, _, window, cx| bar.leave(window, cx)));
    let make = word_button("make-folder", "Create", Room::Open)
        .primary()
        .available(has_name)
        .on_click(cx.listener(|bar, _, window, cx| bar.make_folder(window, cx)));
    let field = Input::new(input).aria_label("Name of the folder");
    line()
        .child(div().flex_1().min_w_0().child(field))
        .child(leave)
        .child(make)
}

/// Something else that the program asks.
fn extra(position: usize, choice: &Choice, now: &str, cx: &Context<PickerBar>) -> AnyElement {
    let bar = cx.entity();
    let title = SharedString::from(choice.title.clone());
    if choice.options.is_empty() {
        return Switch::new(("choice", position))
            .checked(now == "true")
            .label(title.clone())
            .accessibility_label(title)
            .cursor_pointer()
            .on_change(move |on, _, cx| {
                let value = on.to_string();
                bar.update(cx, |bar, cx| bar.choose(position, value, cx));
            })
            .into_any_element();
    }
    let (ids, titles): (Vec<_>, Vec<SharedString>) = choice
        .options
        .iter()
        .map(|(id, title)| (id.clone(), title.clone().into()))
        .unzip();
    let chosen = ids.iter().position(|id| id == now);
    let shown = chosen.map_or(SharedString::default(), |at| titles[at].clone());
    let id = SharedString::from(format!("choice-{position}"));
    let menu = one_of(id, shown, titles, chosen, move |at, cx| {
        bar.update(cx, |bar, cx| bar.choose(position, ids[at].clone(), cx));
    });
    div()
        .flex()
        .items_center()
        .gap(space::SMALL)
        .child(title)
        .child(menu)
        .into_any_element()
}

/// A button with a menu of which one is chosen.
fn one_of(
    id: impl Into<SharedString>,
    now: SharedString,
    titles: Vec<SharedString>,
    chosen: Option<usize>,
    choose: impl Fn(usize, &mut gpui_kit::App) + Clone + 'static,
) -> impl IntoElement {
    let button: Button = word_button(id.into(), now, Room::Open);
    button
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, _| {
            let titles = titles.iter().cloned().enumerate();
            titles.fold(menu, |menu, (position, title)| {
                let choose = choose.clone();
                let row = PopupMenuItem::new(title).checked(chosen == Some(position));
                menu.item(row.on_click(move |_, _, cx| choose(position, cx)))
            })
        })
}
