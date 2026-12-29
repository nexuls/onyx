//! What the speaker sees in the tab: the slide with its tools, the next one, and the notes.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, Entity, MouseButton, MouseUpEvent, Pixels, Role, SharedString, Size, canvas,
    div, px, relative,
};
use onyx_preview::{Scene, Shade, Show};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::arrangement::Arrangement;
use super::grid_view::GridView;
use super::shared::PanelPlace;
use super::talk_view::TalkView;

/// So much wider is the slide than what is beside it.
const SLIDE: f32 = 2.6;
/// The words above the next slide, with the gap.
const TITLE: f32 = 28.0;
/// In less room, the tools take two lines.
const ONE_LINE: Pixels = px(540.0);

impl TalkView {
    /// Whether the slides that belong here are drawn.
    pub(crate) fn is_settled(&self, cx: &App) -> bool {
        if let Some(grid) = &self.grid {
            return grid.read(cx).is_settled(cx);
        }
        let has_next = match Arrangement::of(self.room) {
            Arrangement::Beside | Arrangement::Below => true,
            Arrangement::Slide | Arrangement::Bare => false,
        };
        let is_next_there = !has_next || self.next.read(cx).is_settled(cx);
        self.current.read(cx).is_settled(cx) && is_next_there
    }

    pub(super) fn speaker(
        &mut self,
        grid: Option<Entity<GridView>>,
        cx: &mut Context<Self>,
    ) -> Div {
        let view = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .text_color(cx.strata().palette().text.hsla())
            .child(Self::measure(cx))
            .child(self.header(cx));
        let arrangement = Arrangement::of(self.room);
        // With no room beside the slide it stands above, but only if it matters now.
        let place = self.talk.read(cx).shared.panel.as_ref().map(|it| it.1);
        let panel = self
            .panel(cx)
            .filter(|_| place != Some(PanelPlace::AboveNotes));
        let above = matches!(arrangement, Arrangement::Slide | Arrangement::Bare) || grid.is_some();
        let view = view.children(panel.filter(|_| above).map(|panel| {
            let panel = panel.max_h(relative(0.5)).p(space::MEDIUM);
            panel
                .border_b_1()
                .border_color(cx.strata().palette().hairline.hsla())
        }));
        let body = match grid {
            Some(grid) => {
                let grid = div().relative().size_full().child(grid);
                grid.children(self.banner(cx))
            }
            None if self.room == Size::default() => div(),
            None => self.slides_beside(cx),
        };
        view.child(div().flex_1().min_h_0().child(body))
    }

    /// What others have to say at once, over the slide or the grid. Clicks go through beside it.
    fn banner(&self, cx: &Context<Self>) -> Option<Div> {
        let banner = self.talk.read(cx).shared.banner.clone()?;
        let place = div().absolute().top_0().left_0().right_0();
        let place = place.flex().justify_center().p(space::MEDIUM);
        Some(place.child(banner))
    }

    /// Remembers how much room the pane gives.
    fn measure(cx: &Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity();
        canvas(
            move |bounds, window, cx| {
                this.update(cx, |view, cx| {
                    if view.room != bounds.size {
                        view.room = bounds.size;
                        cx.on_next_frame(window, |_, _, cx| cx.notify());
                    }
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }

    fn slides_beside(&mut self, cx: &mut Context<Self>) -> Div {
        let arrangement = Arrangement::of(self.room);
        let slide = self.slide(arrangement, cx);
        let slide = match arrangement {
            // There is no room for more slides.
            Arrangement::Bare => slide,
            Arrangement::Beside | Arrangement::Below | Arrangement::Slide => {
                self.with_strip(slide, cx)
            }
        };
        let all = div().size_full().p(space::MEDIUM).flex().gap(space::MEDIUM);
        let share = |part: Div, grow: f32| {
            let part = part.flex_basis(px(0.0)).min_w_0().min_h_0();
            part.flex_grow(grow)
        };
        match arrangement {
            Arrangement::Beside => {
                // The next slide needs less room than what is to be read.
                let read = self.read(cx);
                let place = self.talk.read(cx).shared.panel.as_ref().map(|it| it.1);
                let most = match place {
                    _ if read.is_none() => 1.0,
                    Some(PanelPlace::InsteadOfNotes) => 0.25,
                    Some(PanelPlace::AboveNotes | PanelPlace::Urgent) | None => 0.45,
                };
                let next = self.upcoming(cx).h(self.high(cx)).max_h(relative(most));
                let beside = div().flex().flex_col().gap(space::MEDIUM);
                all.child(share(slide, SLIDE)).child(share(
                    beside
                        .child(next.flex_none())
                        .children(read.map(gpui_kit::Styled::flex_1)),
                    1.0,
                ))
            }
            Arrangement::Below => {
                let read = self.read(cx).map(|read| share(read, 1.0));
                let next = share(self.upcoming(cx), 1.0);
                let below = div().flex().gap(space::MEDIUM).child(next).children(read);
                all.flex_col()
                    .child(share(slide, 2.0))
                    .child(share(below, 1.0))
            }
            Arrangement::Slide | Arrangement::Bare => all.child(slide),
        }
    }

    /// What is read beside the slides: the notes, what others have added, or both.
    fn read(&self, cx: &Context<Self>) -> Option<Div> {
        let place = self.talk.read(cx).shared.panel.as_ref().map(|it| it.1);
        let (panel, notes) = match place {
            None => (None, self.notes(cx)),
            Some(PanelPlace::InsteadOfNotes) => {
                (self.panel(cx).map(gpui_kit::Styled::flex_1), None)
            }
            Some(PanelPlace::AboveNotes | PanelPlace::Urgent) => {
                // However many wait, a part of the notes stays.
                let panel = self.panel(cx).map(|it| it.max_h(relative(0.75)));
                (panel, self.notes(cx))
            }
        };
        if panel.is_none() && notes.is_none() {
            return None;
        }
        let read = div().min_h_0().flex().flex_col().gap(space::MEDIUM);
        Some(read.children(panel).children(notes))
    }

    /// What others have added. After a click there, the keys go to the talk again.
    fn panel(&self, cx: &Context<Self>) -> Option<Div> {
        let (panel, _) = self.talk.read(cx).shared.panel.clone()?;
        let keys = cx.listener(|view, _: &MouseUpEvent, window, cx| view.take_keys(window, cx));
        let place = div().flex().flex_col().min_h_0().flex_shrink(1.0);
        Some(place.on_mouse_up(MouseButton::Left, keys).child(panel))
    }

    /// As much as the next slide needs beside this one, so that the notes follow at once.
    fn high(&self, cx: &Context<Self>) -> Pixels {
        let talk = self.talk.read(cx);
        let next = talk.show.next().unwrap_or_else(|| talk.slide());
        let ratio = talk.deck.pages().get(next);
        let ratio = ratio.map_or(1.0, |page| page.height / page.width);
        let width = (self.room.width - space::MEDIUM * 3.0) / (SLIDE + 1.0);
        width * ratio + px(TITLE)
    }

    /// The slide that is on, and below it what can be done with it.
    fn slide(&self, arrangement: Arrangement, cx: &Context<Self>) -> Div {
        let talk = self.talk.read(cx);
        let (show, role) = (&talk.show, &talk.role);
        let state: Option<SharedString> = match show.scene() {
            Scene::Empty(Shade::Black) => Some("The screen is black".into()),
            Scene::Empty(Shade::White) => Some("The screen is white".into()),
            Scene::Slide | Scene::Grid { .. } => talk.missing(),
        };
        let tools = div()
            .id("talk-tools")
            .role(Role::Toolbar)
            .aria_label("Presentation tools")
            .test_support()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap(space::SMALL);
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap(space::TIGHT)
            .child(self.steps(cx));
        let tools = if arrangement == Arrangement::Bare {
            tools.child(row)
        } else if !role.may_draw() {
            let views = role.may_choose().then(|| self.views(cx));
            let line = views.is_some().then(|| Self::line(cx));
            tools.child(row.children(line).children(views))
        } else {
            tools.children(self.options(cx)).child(
                row.child(Self::line(cx))
                    .child(self.tools(cx))
                    // It would stand at the end of the first line.
                    .when(self.room.width >= ONE_LINE, |row| row.child(Self::line(cx)))
                    .child(self.views(cx)),
            )
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .children(told(show).map(|words| line(words, true, cx)))
            .children(state.map(|state| line(state, true, cx)))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(self.current.clone())
                    .children(self.banner(cx)),
            )
            .child(tools)
    }

    /// The next slide, with its number.
    fn upcoming(&self, cx: &Context<Self>) -> Div {
        let next = self.talk.read(cx).show.next();
        let slide = match next {
            Some(_) => div().size_full().child(self.next.clone()),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(cx.strata().palette().muted.hsla())
                .child("This is the last slide"),
        };
        let words = next.map_or_else(|| "Next".into(), |next| format!("Next · {}", next + 1));
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .child(line(words.into(), false, cx))
            .child(div().flex_1().min_h_0().child(slide))
    }
}

/// A number that is being typed is told here, and not to the audience.
fn told(show: &Show) -> Option<SharedString> {
    let typed = show.typed()?;
    Some(format!("Go to {typed}, with Enter").into())
}

/// A few quiet words above a slide, or some that matter.
fn line(words: SharedString, matters: bool, cx: &Context<TalkView>) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let color = if matters {
        palette.accent
    } else {
        palette.muted
    };
    div()
        .flex_none()
        .text_size(text::SMALL)
        .text_color(color.hsla())
        .child(words)
}
