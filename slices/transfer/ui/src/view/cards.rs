//! The cards in the corner: running jobs with their buttons, and notices.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress as Bar;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Pixels, Role, SharedString, Window, div, px};
use onyx_transfer::State;
use onyx_ui::tokens::{Palette, bar, radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{QUESTION, TransferView};
use crate::model::Shown;
use crate::model::jobs::Running;
use crate::notice::Offer;
use crate::words;

pub(super) const WIDTH: Pixels = px(340.0);
/// More cards than this would cover the files.
const MOST: usize = 4;

impl TransferView {
    /// The cards that are worth showing, latest below.
    pub(super) fn cards(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let model = self.model.clone();
        let model = model.read(cx);
        let notices = model.notices.iter();
        let mut cards: Vec<(u64, AnyElement)> = notices
            .map(|shown| {
                let card = Self::notice_card(shown, &palette, cx);
                (shown.id, card.into_any_element())
            })
            .collect();
        let jobs = model.jobs.iter().filter(|job| job.visible);
        cards.extend(jobs.map(|job| {
            let card = Self::job_card(job, &palette, cx);
            (job.id, card.into_any_element())
        }));
        self.appearing
            .retain(|id, _| *id == QUESTION || cards.iter().any(|(card, _)| card == id));
        let hidden = cards.len().saturating_sub(MOST);
        let shown: Vec<_> = cards
            .into_iter()
            .skip(hidden)
            .map(|(id, card)| {
                let strength = self.strength(id, window, cx);
                div()
                    .relative()
                    .top(px(8.0) * (1.0 - strength))
                    .opacity(strength)
                    .child(card)
            })
            .collect();
        div()
            .absolute()
            // Above the bar at the bottom, inside the pane.
            .right(space::GAP + space::SMALL)
            .bottom(bar::FOOTER + space::SMALL)
            .w(WIDTH)
            .max_w_full()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .when(hidden > 0, |cards| {
                let more = card(&palette).text_color(palette.muted.hsla());
                cards.child(more.child(format!("{hidden} more")))
            })
            .children(shown)
    }

    pub(super) fn job_card(
        job: &Running,
        palette: &Palette,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = job.id;
        let state = job.control.state();
        let part = job
            .progress
            .as_ref()
            .and_then(onyx_transfer::Progress::part);
        let details = match state {
            State::Paused => "Paused".to_owned(),
            State::Cancelled => "Stopping".to_owned(),
            State::Running => words::progress(job.progress.as_ref(), &job.pace),
        };
        let current = job.progress.as_ref().and_then(|progress| {
            let name = progress.current.name()?;
            Some(SharedString::from(name.display().to_string()))
        });
        let (icon, tip) = match state {
            State::Paused => (IconName::Play, "Go on"),
            State::Running | State::Cancelled => (IconName::Pause, "Pause"),
        };
        let pause = Button::new(("pause", id))
            .ghost()
            .xsmall()
            .icon(icon)
            .tooltip(tip)
            .accessibility_label(tip)
            .on_click(cx.listener(move |view, _, _, cx| {
                view.model
                    .update(cx, |model, cx| model.pause_or_resume(id, cx));
            }));
        let stop = Button::new(("stop", id))
            .ghost()
            .xsmall()
            .icon(IconName::X)
            .tooltip("Stop")
            .accessibility_label("Stop")
            .on_click(cx.listener(move |view, _, _, cx| {
                view.model.update(cx, |model, cx| model.stop(id, cx));
            }));
        let progress = Bar::new(("progress", id))
            .xsmall()
            .color(palette.accent.hsla())
            .accessibility_label("Progress")
            .map(|bar| match part {
                Some(part) => bar.value(part * 100.0),
                None => bar.loading(state == State::Running),
            });
        let title = SharedString::from(job.title.doing.clone());
        card(palette)
            .id(("job", id))
            .role(Role::Group)
            .aria_label(title.clone())
            .test_support()
            .child(
                heading(title)
                    .when(state != State::Cancelled, |line| line.child(pause))
                    .child(stop),
            )
            .child(progress)
            .child(detail(details.into(), palette))
            .children(current.map(|name| detail(name, palette).truncate()))
    }

    fn notice_card(
        shown: &Shown,
        palette: &Palette,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let (id, notice) = (shown.id, &shown.notice);
        let (icon, color) = if notice.trouble {
            (IconName::TriangleAlert, palette.danger)
        } else {
            (IconName::Check, palette.accent)
        };
        let close = Button::new(("close", id))
            .ghost()
            .xsmall()
            .icon(IconName::X)
            .tooltip("Close")
            .accessibility_label("Close the notice")
            .on_click(cx.listener(move |view, _, _, cx| {
                view.model
                    .update(cx, |model, cx| model.close_notice(id, cx));
            }));
        let offer = notice.offer.as_ref().map(|offer| {
            let label = match offer {
                Offer::Undo => "Undo",
                Offer::Delete(_) => "Delete for good…",
            };
            let button = Button::new(("offer", id)).small().label(label);
            div()
                .flex()
                .justify_end()
                .child(button.on_click(cx.listener(move |view, _, _, cx| {
                    view.model
                        .update(cx, |model, cx| model.accept_offer(id, cx));
                })))
        });
        let title = SharedString::from(notice.title.clone());
        let mark = Icon::new(icon).with_size(px(16.0)).text_color(color.hsla());
        card(palette)
            .id(("notice", id))
            .role(if notice.trouble {
                Role::Alert
            } else {
                Role::Status
            })
            .aria_label(title.clone())
            .test_support()
            .child(heading_with(Some(mark), title).child(close))
            .children(
                notice
                    .lines
                    .iter()
                    .cloned()
                    .map(|line| detail(line.into(), palette)),
            )
            .children(offer)
    }
}

/// The background of a card. The mouse does not reach what is below.
fn card(palette: &Palette) -> Div {
    div()
        .occlude()
        .p(space::SMALL)
        .pl(space::MEDIUM)
        .flex()
        .flex_col()
        .gap(space::TIGHT)
        .rounded(radius::PANEL)
        .border_1()
        .border_color(palette.hairline.hsla())
        .bg(palette.float.hsla())
        .shadow_lg()
        .text_sm()
}

fn heading(title: SharedString) -> Div {
    heading_with(None, title)
}

/// A title, with room for buttons after it.
fn heading_with(icon: Option<Icon>, title: SharedString) -> Div {
    div()
        .flex()
        .items_center()
        .gap(space::SMALL)
        .children(icon)
        .child(div().flex_1().min_w_0().line_clamp(2).child(title))
}

pub(super) fn detail(text: SharedString, palette: &Palette) -> Div {
    div()
        .text_size(text::SMALL)
        .text_color(palette.muted.hsla())
        .child(text)
}
