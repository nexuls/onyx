//! How every page of the settings is laid out: titled groups of rows, with the
//! name of a setting on the left and its control on the right.

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, IntoElement, RenderOnce, SharedString, Window, div, px};

use crate::tokens::{Palette, space, text};
use crate::{ActiveStrata as _, ToHsla as _};

/// Settings that belong together, below a title.
#[derive(IntoElement)]
pub struct SettingsGroup {
    title: SharedString,
    about: Option<SharedString>,
    rows: Vec<AnyElement>,
}

impl SettingsGroup {
    /// An empty group.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            about: None,
            rows: Vec::new(),
        }
    }

    /// A quiet line below the title.
    #[must_use]
    pub fn about(mut self, about: impl Into<SharedString>) -> Self {
        self.about = Some(about.into());
        self
    }
}

impl ParentElement for SettingsGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.rows.extend(elements);
    }
}

impl RenderOnce for SettingsGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.strata().palette();
        let line = palette.hairline.hsla();
        let rows = self.rows.into_iter().enumerate().map(move |(index, row)| {
            div()
                .when(index > 0, |place| place.border_t_1().border_color(line))
                .child(row)
        });
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_sm()
                    // Many system fonts have no bolder weight, so colour sets
                    // it apart from the rows.
                    .text_color(palette.muted.hsla())
                    .child(self.title),
            )
            .children(self.about.map(|about| quiet(about, &palette)))
            .child(div().mt(space::TIGHT).flex().flex_col().children(rows))
    }
}

/// One setting. Its control is the child.
#[derive(IntoElement)]
pub struct SettingsRow {
    title: SharedString,
    about: Option<SharedString>,
    control: Vec<AnyElement>,
}

impl SettingsRow {
    /// A row without a control yet.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            about: None,
            control: Vec::new(),
        }
    }

    /// A quiet line that explains the setting.
    #[must_use]
    pub fn about(mut self, about: impl Into<SharedString>) -> Self {
        self.about = Some(about.into());
        self
    }
}

impl ParentElement for SettingsRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.control.extend(elements);
    }
}

impl RenderOnce for SettingsRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.strata().palette();
        div()
            .min_h(px(36.0))
            .py(space::SMALL)
            .flex()
            // In a narrow window the control moves below the name.
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(space::SMALL)
            .child(
                div()
                    .min_w_0()
                    .text_sm()
                    .child(self.title)
                    .children(self.about.map(|about| quiet(about, &palette))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(space::SMALL)
                    .children(self.control),
            )
    }
}

fn quiet(text: SharedString, palette: &Palette) -> impl IntoElement {
    div()
        .text_size(text::SMALL)
        .text_color(palette.muted.hsla())
        .child(text)
}
