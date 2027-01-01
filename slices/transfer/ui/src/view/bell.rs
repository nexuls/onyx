//! The bell at the end of the bar, and the list it opens: running jobs, and what was said
//! lately. A card that has gone can be read again there.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, MouseButton, Role, SharedString, Window, div, px};
use onyx_ui::components::{Room, icon_button, word_button};
use onyx_ui::tokens::{Palette, PaneSizes as _, bar, radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::TransferView;
use super::body::Body;
use super::cards::WIDTH;
use crate::TransferModel;
use crate::actions::{Dismiss, NOTICES};
use crate::notice::Notice;

impl TransferView {
    /// A button for the corner at the bottom of the window. It says how many jobs run, and
    /// whether something was missed.
    #[must_use]
    pub fn bell(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let model = self.model.read(cx);
        let jobs = model.jobs.iter().filter(|job| job.visible).count();
        let jobs = match jobs {
            0 => None,
            1 => Some("1 job".to_owned()),
            jobs => Some(format!("{jobs} jobs")),
        };
        let mut label = "Notifications".to_owned();
        if let Some(jobs) = &jobs {
            label = format!("{label}, {jobs}");
        }
        if model.missed {
            label.push_str(", something new");
        }
        let accent = cx.strata().palette().accent.hsla();
        let button = match jobs {
            Some(jobs) => word_button("bell", jobs, Room::Row)
                .ghost()
                .icon(IconName::Bell),
            None => icon_button("bell", IconName::Bell, Room::Row),
        };
        let button = button
            .tooltip("Notifications")
            .accessibility_label(label)
            .on_click(cx.listener(|view, _, window, cx| view.toggle_list(window, cx)));
        div()
            .relative()
            .flex_none()
            .child(button)
            .children(model.missed.then(|| {
                let dot = div().absolute().top(px(1.0)).right(px(1.0));
                dot.size(px(6.0)).rounded_full().bg(accent)
            }))
    }

    /// Everything that was said, the last first, below the jobs that run.
    pub(super) fn told(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let model = self.model.clone();
        let model = model.read(cx);
        let nothing = model.told.is_empty() && model.jobs.is_empty();
        let clear = (!model.told.is_empty()).then(|| {
            let clear = word_button("clear", "Clear", Room::Row).ghost();
            clear.on_click(cx.listener(|view, _, _, cx| {
                view.model.update(cx, TransferModel::forget_told);
            }))
        });
        let head = div()
            .flex_none()
            .h(px(32.0))
            .pl(space::MEDIUM)
            .pr(space::SMALL)
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::MEDIUM)
                    .child("Notifications"),
            )
            .children(clear);
        let jobs = model.jobs.iter();
        let jobs = jobs.map(|job| Self::job_card(job, &palette, cx).into_any_element());
        let told = model.told.iter().enumerate();
        let told = told.map(|(place, notice)| line(place, notice, &palette).into_any_element());
        let nothing = nothing.then(|| {
            div()
                .px(space::TIGHT)
                .pb(space::SMALL)
                .text_color(palette.muted.hsla())
                .child("Nothing has been said yet.")
        });
        let panel = div()
            .id("notices")
            .role(Role::Dialog)
            .aria_label("List of notifications")
            .test_support()
            .key_context(NOTICES)
            .track_focus(&self.list)
            .on_action(cx.listener(|view, _: &Dismiss, window, cx| view.toggle_list(window, cx)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .absolute()
            .right(cx.strata().panes.around() + space::TIGHT)
            .bottom(cx.strata().panes.around() + bar::FOOTER + space::TIGHT)
            .w(WIDTH)
            .max_w_full()
            .max_h(window.viewport_size().height * 0.6)
            .overflow_hidden()
            .flex()
            .flex_col()
            .rounded(radius::PANEL)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.float.hsla())
            .shadow_lg()
            .text_sm()
            .child(head)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .px(space::SMALL)
                    .pb(space::SMALL)
                    .flex()
                    .flex_col()
                    .gap(space::SMALL)
                    .children(jobs)
                    .children(told)
                    .children(nothing),
            );
        // A press beside it only closes it, also one on the bell.
        Self::layer()
            .id("beside-notices")
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _, window, cx| view.toggle_list(window, cx)),
            )
            .child(panel)
    }
}

fn line(place: usize, notice: &Notice, palette: &Palette) -> impl IntoElement + use<> {
    let (icon, color) = if notice.trouble {
        (IconName::TriangleAlert, palette.danger)
    } else {
        (IconName::Check, palette.accent)
    };
    let title = SharedString::from(notice.title.clone());
    div()
        .id(("told", place))
        .role(Role::ListItem)
        .aria_label(title.clone())
        .test_support()
        .px(space::TIGHT)
        .flex()
        .gap(space::SMALL)
        .child(
            div()
                .flex_none()
                .pt(px(2.0))
                .child(Icon::new(icon).with_size(px(14.0)).text_color(color.hsla())),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(space::TIGHT)
                .child(div().font_weight(FontWeight::MEDIUM).child(title))
                .children(Body::of(notice, ("told-words", place))),
        )
}
