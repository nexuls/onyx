//! [`TalkView`]: a talk as the audience sees it in a window, or as the speaker sees it in a
//! tab.

use std::time::{Duration, Instant};

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Entity, FocusHandle, MouseExitEvent, MouseMoveEvent, Pixels, Role,
    SharedString, Size, Subscription, Task, Window, black, canvas, div, px, white,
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

pub(crate) struct TalkView {
    pub(super) talk: Entity<Presentation>,
    /// Whom it is for.
    pub(super) part: Part,
    pub(super) current: Entity<SlideView>,
    pub(super) next: Entity<SlideView>,
    /// While it is open here.
    pub(super) grid: Option<Entity<GridView>>,
    /// The same for the slides beside.
    strip: Option<Entity<StripView>>,
    pub(super) floating: Floating,
    /// What the tab gives to the speaker.
    pub(super) room: Size<Pixels>,
    pub(super) opened: Instant,
    /// Whether the slides have filled a screen.
    pub(super) was_full: bool,
    focus: FocusHandle,
    /// Hides the pointer. Begun again whenever it moves.
    rest: Option<Task<()>>,
    _ticking: Task<()>,
    _changed: [Subscription; 2],
}

impl TalkView {
    /// The slides, which fill a window of their own.
    pub(super) fn for_all(
        talk: Entity<Presentation>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        window.set_window_title(&format!("{} – Presentation", talk.read(cx).name));
        let view = Self::new(talk, Part::Audience, cx);
        window.focus(&view.focus, cx);
        view
    }

    /// The view of the speaker, for a tab.
    pub(crate) fn for_speaker(talk: Entity<Presentation>, cx: &mut Context<Self>) -> Self {
        Self::new(talk, Part::Speaker, cx)
    }

    fn new(talk: Entity<Presentation>, part: Part, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let current = cx.new(|cx| SlideView::new(talk.clone(), Which::Current, focus.clone(), cx));
        Self {
            next: cx.new(|cx| SlideView::new(talk.clone(), Which::Next, focus.clone(), cx)),
            grid: None,
            strip: None,
            floating: Floating::new(cx),
            room: Size::default(),
            opened: cx.background_executor().now(),
            was_full: false,
            part,
            focus,
            rest: None,
            _ticking: Self::tick(cx),
            _changed: [
                cx.observe(&talk, |_, _, cx| cx.notify()),
                Self::watch_picture(&current, cx),
            ],
            current,
            talk,
        }
    }

    /// The clocks of the speaker go on. The other view looks whether it fills the screen.
    fn tick(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                let ticked = view.update(cx, |view: &mut Self, cx| {
                    if view.part == Part::Speaker || !view.was_full {
                        cx.notify();
                    }
                });
                if ticked.is_err() {
                    return;
                }
            }
        })
    }

    pub(crate) const fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    /// After a click on a button, the keys go to the talk again.
    pub(super) fn take_keys(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// The grid, if it was opened here: the audience need not see how the speaker looks for
    /// a slide.
    fn grid(&mut self, cx: &mut Context<Self>) -> Option<Entity<GridView>> {
        let talk = self.talk.read(cx);
        let is_open = matches!(talk.show.scene(), Scene::Grid { .. });
        if !is_open || talk.asked_in != self.part {
            self.grid = None;
            return None;
        }
        if self.grid.is_none() {
            let talk = self.talk.clone();
            self.grid = Some(cx.new(|cx| GridView::new(talk, cx)));
        }
        self.grid.clone()
    }

    /// The slides beside, if they are wanted here.
    pub(super) fn strip(&mut self, cx: &mut Context<Self>) -> Option<Entity<StripView>> {
        let talk = self.talk.read(cx);
        // An empty screen has to be empty.
        let fits = self.part == Part::Speaker || talk.show.scene() == Scene::Slide;
        if talk.strip(self.part) == Strip::Hidden || !fits {
            self.strip = None;
            return None;
        }
        if self.strip.is_none() {
            let talk = self.talk.clone();
            let part = self.part;
            self.strip = Some(cx.new(|cx| StripView::new(talk, part, cx)));
        }
        self.strip.clone()
    }

    /// Something with the slides beside it.
    pub(super) fn with_strip(&mut self, content: Div, cx: &mut Context<Self>) -> Div {
        let content = content.flex_1().min_w_0().min_h_0();
        let all = div().size_full().flex();
        match (self.strip(cx), self.talk.read(cx).strip(self.part)) {
            (Some(strip), Strip::Left) => all.child(strip).child(content),
            (Some(strip), Strip::Bottom) => all.flex_col().child(content).child(strip),
            (Some(_), Strip::Hidden) | (None, _) => all.child(content),
        }
    }

    fn wake(&mut self, event: &MouseMoveEvent, window: &Window, cx: &mut Context<Self>) {
        if self.part == Part::Audience {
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
                if view.part == Part::Audience && is_free {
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
        self.tell_seen(window, cx);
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
        let typed = talk.show.typed().filter(|_| talk.asked_in == self.part);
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

impl Render for TalkView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let part = self.part;
        let (words, content) = match part {
            Part::Audience => {
                let title = self.title(window, cx);
                let slides = self.slides(window, cx);
                let content = div().size_full().flex().flex_col().children(title);
                let content = content.child(div().flex_1().min_h_0().child(slides));
                ("Presentation", content)
            }
            Part::Speaker => {
                let grid = self.grid(cx);
                ("Speaker view", self.speaker(grid, cx))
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
        let view = hear(view, &self.talk, part);
        if is_writing {
            view
        } else {
            hear_digits(view, &self.talk, part)
        }
    }
}
