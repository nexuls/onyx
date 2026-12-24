//! [`AppearanceView`]: the page with everything on offer.
//!
//! A click takes effect at once in the whole window, which is the best preview
//! there is. Nothing needs to be confirmed, and going back is one more click.

use std::sync::Arc;

use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyBinding, Role,
    SharedString, Subscription, Window, actions, div,
};
use onyx_appearance::{Catalogue, IconOption, ThemeOption};
use onyx_theme::Palette;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::card::{card, group};
use crate::{AppearanceModel, preview};

const KEY_CONTEXT: &str = "Appearance";

actions!(appearance, [Close]);

/// The user is done with the page.
#[derive(Clone, Copy, Debug)]
pub struct Closed;

/// Binds the keys of the page. Call once at the start.
pub fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Close, Some(KEY_CONTEXT))]);
}

/// The page where the user picks a theme and icons.
pub struct AppearanceView {
    model: Entity<AppearanceModel>,
    focus: FocusHandle,
    _model_changes: Subscription,
}

impl EventEmitter<Closed> for AppearanceView {}

impl Focusable for AppearanceView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AppearanceView {
    /// Opens the page and starts looking for installed themes.
    pub fn new(model: Entity<AppearanceModel>, cx: &mut Context<Self>) -> Self {
        model.update(cx, AppearanceModel::list);
        Self {
            _model_changes: cx.observe(&model, |_, _, cx| cx.notify()),
            focus: cx.focus_handle(),
            model,
        }
    }

    fn header(palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let about = "Themes give Onyx their colours. All of them stay readable.";
        div()
            .flex()
            .items_start()
            .justify_between()
            .gap(space::MEDIUM)
            .child(
                div().child(div().text_xl().child("Appearance")).child(
                    div()
                        .text_sm()
                        .text_color(palette.muted.hsla())
                        .child(about),
                ),
            )
            .child(
                Button::new("done")
                    .label("Done")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Closed))),
            )
    }

    fn theme_card(&self, option: &ThemeOption, palette: &Palette, cx: &App) -> AnyElement {
        let model = self.model.clone();
        let choice = option.choice.clone();
        let chosen = self.model.read(cx).settings().theme == choice;
        card(
            SharedString::from(format!("theme {choice}")),
            option.title.clone(),
            chosen,
            preview::theme(&option.palette),
            palette,
            move |_, cx| model.update(cx, |model, cx| model.choose_theme(choice.clone(), cx)),
        )
    }

    fn icon_card(&self, option: &IconOption, palette: &Palette, cx: &App) -> AnyElement {
        let model = self.model.clone();
        let choice = option.choice.clone();
        let chosen = self.model.read(cx).settings().icons == choice;
        card(
            SharedString::from(format!("icons {choice}")),
            option.title.clone(),
            chosen,
            preview::icons(&option.icons, palette),
            palette,
            move |_, cx| model.update(cx, |model, cx| model.choose_icons(choice.clone(), cx)),
        )
    }

    /// Icons come right after the first group, because the lists of installed
    /// themes can be long.
    fn groups(&self, catalogue: &Catalogue, palette: &Palette, cx: &App) -> Vec<gpui_kit::Div> {
        let mut groups: Vec<_> = catalogue
            .themes
            .iter()
            .map(|themes| {
                let cards = themes.themes.iter();
                let cards = cards.map(|option| self.theme_card(option, palette, cx));
                group(themes.title, cards.collect(), palette)
            })
            .collect();
        let icons = catalogue.icons.iter();
        let icons = icons.map(|option| self.icon_card(option, palette, cx));
        let icons = group("Icons", icons.collect(), palette);
        groups.insert(groups.len().min(1), icons);
        groups
    }
}

impl Render for AppearanceView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let model = self.model.read(cx);
        let problems: Vec<_> = model.problems().map(ToOwned::to_owned).collect();
        let catalogue = model.catalogue().map(Arc::clone);
        let page = div()
            .flex()
            .flex_col()
            .gap(space::LARGE)
            .p(space::LARGE)
            .child(Self::header(&palette, cx))
            .children(problems.into_iter().map(|problem| {
                div()
                    .text_sm()
                    .text_color(palette.danger.hsla())
                    .child(problem)
            }));
        let page = match catalogue {
            Some(catalogue) => page.children(self.groups(&catalogue, &palette, cx)),
            None => page.child(
                div()
                    .text_color(palette.muted.hsla())
                    .child("Looking for installed themes…"),
            ),
        };
        div()
            .id("appearance")
            .role(Role::Group)
            .aria_label("Appearance")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.emit(Closed)))
            .size_full()
            .child(div().size_full().child(page).overflow_y_scrollbar())
    }
}
