//! [`ShowWindow`]: a window of a talk, for the audience or for the speaker.

use std::time::Duration;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Entity, FocusHandle, MouseExitEvent, MouseMoveEvent, Role,
    SharedString, Subscription, Task, Window, black, canvas, div, px, white,
};
use onyx_preview::{Scene, Shade, Strip};

use super::Presentation;
use super::commands::{TALK, TALK_TEXT, hear, hear_digits};
use super::floating::Floating;
use super::grid_view::GridView;
use super::pointer::hide_pointer;
use super::slide_view::{SlideView, Which};
use super::strip::StripView;
use super::windows::Part;

/// The pointer is hidden when it has rested for this long.
const REST: Duration = Duration::from_secs(2);

pub(super) struct ShowWindow {
    pub(super) talk: Entity<Presentation>,
    /// The part that it was opened for.
    part: Part,
    pub(super) current: Entity<SlideView>,
    pub(super) next: Entity<SlideView>,
    /// While it is open here.
    grid: Option<Entity<GridView>>,
    /// The same for the slides beside.
    strip: Option<Entity<StripView>>,
    pub(super) floating: Floating,
    focus: FocusHandle,
    /// Hides the pointer. Begun again whenever it moves.
    rest: Option<Task<()>>,
    _ticking: Task<()>,
    _changed: Subscription,
}

impl ShowWindow {
    pub(super) fn new(
        talk: Entity<Presentation>,
        part: Part,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let title = match part {
            Part::Audience => format!("{} – Presentation", talk.read(cx).name),
            Part::Speaker => format!("{} – Speaker view", talk.read(cx).name),
        };
        window.set_window_title(&title);
        Self {
            current: cx.new(|cx| SlideView::new(talk.clone(), Which::Current, focus.clone(), cx)),
            next: cx.new(|cx| SlideView::new(talk.clone(), Which::Next, focus.clone(), cx)),
            grid: None,
            strip: None,
            floating: Floating::new(cx),
            part,
            focus,
            rest: None,
            _ticking: Self::tick(cx),
            _changed: cx.observe(&talk, |_, _, cx| cx.notify()),
            talk,
        }
    }

    /// The clocks of the speaker go on.
    fn tick(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                let ticked = view.update(cx, |view: &mut Self, cx| {
                    if view.part(cx) == Part::Speaker {
                        cx.notify();
                    }
                });
                if ticked.is_err() {
                    return;
                }
            }
        })
    }

    pub(super) const fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    /// After a click on a button, the keys go to the talk again.
    pub(super) fn take_keys(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    pub(super) fn part(&self, cx: &Context<Self>) -> Part {
        self.talk.read(cx).now(self.part)
    }

    /// The grid, if it belongs here: the audience need not see how the speaker looks for a
    /// slide.
    fn grid(&mut self, cx: &mut Context<Self>) -> Option<Entity<GridView>> {
        let talk = self.talk.read(cx);
        let is_open = matches!(talk.show.scene(), Scene::Grid { .. });
        let is_mine = self.part(cx) == Part::Speaker || !talk.has_speaker();
        if !(is_open && is_mine) {
            self.grid = None;
            return None;
        }
        if self.grid.is_none() {
            let talk = self.talk.clone();
            self.grid = Some(cx.new(|cx| GridView::new(talk, cx)));
        }
        self.grid.clone()
    }

    /// The slides beside, which the audience sees only if nobody else can.
    pub(super) fn strip(&mut self, cx: &mut Context<Self>) -> Option<Entity<StripView>> {
        let talk = self.talk.read(cx);
        let is_mine = self.part(cx) == Part::Speaker
            // An empty screen has to be empty.
            || (!talk.has_speaker() && talk.show.scene() == Scene::Slide);
        if talk.desk.strip == Strip::Hidden || !is_mine {
            self.strip = None;
            return None;
        }
        if self.strip.is_none() {
            let talk = self.talk.clone();
            self.strip = Some(cx.new(|cx| StripView::new(talk, cx)));
        }
        self.strip.clone()
    }

    /// Something with the slides beside it.
    pub(super) fn with_strip(&mut self, content: Div, cx: &mut Context<Self>) -> Div {
        let content = content.flex_1().min_w_0().min_h_0();
        let all = div().size_full().flex();
        match (self.strip(cx), self.talk.read(cx).desk.strip) {
            (Some(strip), Strip::Left) => all.child(strip).child(content),
            (Some(strip), Strip::Bottom) => all.flex_col().child(content).child(strip),
            (Some(_), Strip::Hidden) | (None, _) => all.child(content),
        }
    }

    fn wake(&mut self, event: &MouseMoveEvent, window: &Window, cx: &mut Context<Self>) {
        if self.part(cx) == Part::Audience {
            self.come_near(event.position, cx);
        }
        if !self.current.read(cx).is_at(event.position) {
            self.point_away(cx);
        }
        self.rest = Some(cx.spawn_in(window, async move |view, cx| {
            cx.background_executor().timer(REST).await;
            let _ = view.update_in(cx, |view, window, cx| {
                let at = window.mouse_position();
                let dock = view.talk.read(cx).desk.dock;
                let is_free =
                    !view.current.read(cx).is_writing() && !view.floating.is_over(at, dock);
                if view.part(cx) == Part::Audience && is_free {
                    if !view.floating.is_leaving() {
                        view.floating.hide();
                        cx.notify();
                    }
                    if window.is_window_hovered() {
                        hide_pointer(window, cx);
                    }
                }
            });
        }));
    }

    /// The pointer is on something else than the slide.
    pub(super) fn point_away(&self, cx: &mut Context<Self>) {
        self.talk.update(cx, |talk, cx| talk.point(None, cx));
    }

    /// Hears that the pointer has left the window.
    fn watch_exit(cx: &Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity();
        canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                    if phase.bubble() {
                        this.update(cx, |view, cx| view.point_away(cx));
                    }
                });
            },
        )
        .absolute()
    }

    fn slides(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let content = match (self.grid(cx), self.talk.read(cx).show.scene()) {
            (Some(grid), _) => return div().size_full().child(grid),
            (None, Scene::Empty(Shade::Black)) => None,
            (None, Scene::Empty(Shade::White)) => {
                Some(div().size_full().bg(white()).into_any_element())
            }
            (None, Scene::Slide | Scene::Grid { .. }) => {
                Some(self.current.clone().into_any_element())
            }
        };
        let talk = self.talk.read(cx);
        let typed = talk.show.typed().filter(|_| !talk.has_speaker());
        let stage = div()
            .relative()
            .children(content)
            .children(typed.map(bubble))
            .children(self.floating(window, cx));
        self.with_strip(stage, cx).bg(black())
    }
}

/// What was typed of a number, where nothing else tells it.
fn bubble(typed: usize) -> AnyElement {
    let words = SharedString::from(format!("Go to {typed}"));
    div()
        .absolute()
        .bottom(px(32.0))
        .w_full()
        .flex()
        .justify_center()
        .child(
            div()
                .id("typed")
                .role(Role::Status)
                .aria_label(words.clone())
                .test_support()
                .px(px(20.0))
                .py(px(8.0))
                .rounded_full()
                .bg(black().opacity(0.75))
                .text_size(px(22.0))
                .text_color(white())
                .child(words),
        )
        .into_any_element()
}

impl Render for ShowWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let part = self.part(cx);
        let (words, content) = match part {
            Part::Audience => ("Presentation", self.slides(window, cx).into_any_element()),
            Part::Speaker => {
                let grid = self.grid(cx);
                let content = self.speaker(grid, window, cx).into_any_element();
                ("Speaker view", content)
            }
        };
        let is_writing = self.current.read(cx).is_writing();
        let keys = if is_writing { TALK_TEXT } else { TALK };
        let view = div()
            .id("talk")
            .role(Role::Main)
            .aria_label(words)
            .key_context(keys)
            .track_focus(&self.focus)
            .test_support()
            .size_full()
            .on_mouse_move(cx.listener(|view, event, window, cx| {
                view.wake(event, window, cx);
            }))
            .child(content)
            .child(Self::watch_exit(cx));
        let view = hear(view, &self.talk);
        if is_writing {
            view
        } else {
            hear_digits(view, &self.talk)
        }
    }
}
