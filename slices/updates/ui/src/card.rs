//! [`UpdateCard`]: tells about a new version in the lower left corner, away from the cards of
//! the jobs. It takes no keys, so nobody installs anything while typing.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, FontWeight, Pixels, Role, Subscription, Window, div, px};
use onyx_ui::components::{Room, icon_button, word_button};
use onyx_ui::tokens::{PaneSizes as _, bar, motion, radius, space, text};
use onyx_ui::{ActiveStrata as _, Glide, ToHsla as _};

use crate::UpdateModel;
use crate::state::State;

const WIDTH: Pixels = px(320.0);

/// The card. It has no size while there is nothing to say.
pub struct UpdateCard {
    model: Entity<UpdateModel>,
    /// Comes up slowly. `None` while it is away.
    strength: Option<Glide<f32>>,
    _changes: Subscription,
}

impl UpdateCard {
    /// The card for this model.
    pub fn new(model: Entity<UpdateModel>, cx: &mut Context<Self>) -> Self {
        Self {
            _changes: cx.observe(&model, |_, _, cx| cx.notify()),
            model,
            strength: None,
        }
    }

    fn buttons(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let model = self.model.read(cx);
        // Later on the user has decided already.
        let page = if let State::Found(offer) = &model.state {
            Some(offer.page.clone())
        } else {
            None
        };
        let news = page.map(|page| {
            word_button("update-news", "What is new", Room::Bar)
                .ghost()
                .on_click(move |_, _, cx| cx.open_url(&page))
        });
        let next = model.next().map(|words| {
            word_button("update-next", words, Room::Bar)
                .primary()
                .on_click(cx.listener(|card, _, _, cx| {
                    card.model.update(cx, UpdateModel::go_on);
                }))
        });
        let later = next.is_some().then(|| {
            word_button("update-later", "Later", Room::Bar)
                .ghost()
                .on_click(cx.listener(|card, _, _, cx| card.model.update(cx, UpdateModel::hide)))
        });
        div()
            .pt(space::TIGHT)
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(space::TIGHT)
            .children(news)
            .children(later)
            .children(next)
    }
}

impl Render for UpdateCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.model.read(cx).is_shown() {
            self.strength = None;
            return div();
        }
        let strength = match &self.strength {
            Some(strength) => strength.clone(),
            None => Glide::from(0.0, window, cx),
        };
        self.strength = Some(strength.clone());
        let strength = strength.to(1.0, motion::normal(), window, cx);
        let palette = cx.strata().palette();
        let model = self.model.read(cx);
        let (title, about) = (model.title(), model.about());
        let (icon, color) = if matches!(model.state, State::Failed(..)) {
            (IconName::TriangleAlert, palette.danger)
        } else {
            (IconName::Download, palette.accent)
        };
        let part = if let State::Loading(_, part) = model.state {
            Some(part)
        } else {
            None
        };
        let progress = part.map(|part| {
            Progress::new("update-progress")
                .xsmall()
                .color(palette.accent.hsla())
                .accessibility_label("Progress")
                .value(part * 100.0)
        });
        let stop = part.map(|_| {
            icon_button("update-stop", IconName::X, Room::Row)
                .tooltip("Stop the download")
                .accessibility_label("Stop the download")
                .on_click(cx.listener(|card, _, _, cx| card.model.update(cx, UpdateModel::stop)))
        });
        let mark = Icon::new(icon).with_size(px(16.0)).text_color(color.hsla());
        let heading = div()
            .flex()
            .items_center()
            .gap(space::SMALL)
            .child(mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .child(title.clone()),
            )
            .children(stop);
        let card = div()
            .id("update")
            .role(Role::Status)
            .aria_label(title)
            .test_support()
            .occlude()
            .p(space::MEDIUM)
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .rounded(radius::PANEL)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.float.hsla())
            .text_color(palette.text.hsla())
            .shadow_lg()
            .text_sm()
            .child(heading)
            .children(progress)
            .children(about.map(|about| {
                div()
                    .text_size(text::SMALL)
                    .text_color(palette.muted.hsla())
                    .child(about)
            }))
            .child(self.buttons(cx));
        div()
            .absolute()
            .left(cx.strata().panes.around() + space::SMALL)
            .bottom(cx.strata().panes.around() + bar::FOOTER + space::SMALL)
            .w(WIDTH)
            .max_w_full()
            .opacity(strength)
            .child(div().relative().top(px(8.0) * (1.0 - strength)).child(card))
    }
}
