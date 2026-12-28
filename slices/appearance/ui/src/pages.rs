//! The pages with everything on offer: one for themes and one for icons.
//!
//! A click takes effect at once in the whole window, which is the best preview
//! there is. Nothing needs to be confirmed, and going back is one more click.

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, Entity, SharedString, div};
use onyx_appearance::{IconOption, ThemeOption};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::card::{card, group};
use crate::{AppearanceModel, preview};

/// The themes, with `columns` of them beside each other. Call
/// [`AppearanceModel::list`] before, which looks for them.
pub fn theme_page(model: &Entity<AppearanceModel>, columns: u16, cx: &App) -> Div {
    let page = page(model, cx);
    let Some(catalogue) = model.read(cx).catalogue() else {
        return page.child(looking("Looking for installed themes…", cx));
    };
    page.children(catalogue.themes.iter().map(|themes| {
        let cards = themes.themes.iter();
        let cards = cards.map(|option| theme_card(model, option, cx));
        group(themes.title, columns, cards.collect())
    }))
}

/// The icon packs, in the same way.
pub fn icon_page(model: &Entity<AppearanceModel>, columns: u16, cx: &App) -> Div {
    let page = page(model, cx);
    let Some(catalogue) = model.read(cx).catalogue() else {
        return page.child(looking("Looking for installed icons…", cx));
    };
    let cards = catalogue.icons.iter();
    let cards = cards.map(|option| icon_card(model, option, cx));
    page.child(group("Icon packs", columns, cards.collect()))
}

/// Starts with what is wrong, if anything is.
fn page(model: &Entity<AppearanceModel>, cx: &App) -> Div {
    let danger = cx.strata().palette().danger.hsla();
    let problems = model.read(cx).problems().map(|problem| {
        let problem = SharedString::from(problem.to_owned());
        div().text_sm().text_color(danger).child(problem)
    });
    div()
        .flex()
        .flex_col()
        .gap(space::LARGE)
        .children(problems.collect::<Vec<_>>())
}

fn looking(text: &'static str, cx: &App) -> impl IntoElement + use<> {
    let muted = cx.strata().palette().muted.hsla();
    div().text_sm().text_color(muted).child(text)
}

fn theme_card(model: &Entity<AppearanceModel>, option: &ThemeOption, cx: &App) -> AnyElement {
    let choice = option.choice.clone();
    let chosen = choice.stands_for(&model.read(cx).settings().theme);
    let model = model.clone();
    card(
        SharedString::from(format!("theme {choice}")),
        option.title.clone(),
        chosen,
        preview::theme(&option.sides),
        &cx.strata().palette(),
        move |_, cx| model.update(cx, |model, cx| model.choose_theme(choice.clone(), cx)),
    )
}

fn icon_card(model: &Entity<AppearanceModel>, option: &IconOption, cx: &App) -> AnyElement {
    let choice = option.choice.clone();
    let chosen = model.read(cx).settings().icons == choice;
    let model = model.clone();
    let palette = cx.strata().palette();
    card(
        SharedString::from(format!("icons {choice}")),
        option.title.clone(),
        chosen,
        preview::icons(&option.icons, &palette),
        &palette,
        move |_, cx| {
            model.update(cx, |model, cx| {
                model.change(cx, |settings| settings.icons = choice.clone());
            });
        },
    )
}
