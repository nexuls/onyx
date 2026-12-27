//! The toolbox over the slides. It is there while the pointer is near, and can be moved to
//! another place with its handle.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::motion::transition;
use gpui_kit::component::Icon;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Bounds, Context, Div, Empty, MouseButton, MouseMoveEvent, Pixels, Point, Role,
    Size, Task, Window, canvas, div, px,
};
use onyx_preview::{Dock, Scene};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{button, motion, radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::Presentation;
use super::commands::{LeaveTalk, MoveToolbox, TALK, ToggleSpeakerView};
use super::pulling::{Grip, Pull};
use super::toolbox::group;
use super::window::ShowWindow;

/// So near the pointer brings it.
const NEAR: Pixels = px(90.0);
/// It goes so long after the pointer has.
const STAYS: Duration = Duration::from_millis(500);
/// So long people can see where it went after it was moved.
const SETTLED: Duration = Duration::from_secs(2);
/// At the beginning it shows itself, so that people know where to look for it.
const GREETING: Duration = Duration::from_secs(4);

/// Whether the toolbox is there, and where.
pub(super) struct Floating {
    is_shown: bool,
    /// Takes it away soon.
    leaving: Option<Task<()>>,
    /// How large it was when it was seen last.
    size: Size<Pixels>,
    /// The same without what belongs to the tool, which may be on either side of it.
    pub(super) tools: Bounds<Pixels>,
    /// The slide with the room around it.
    pub(super) stage: Bounds<Pixels>,
    pub(super) pull: Pull,
    /// Where on the tools the hand took hold.
    pub(super) hold: Point<Pixels>,
}

impl Floating {
    pub(super) fn new(cx: &Context<ShowWindow>) -> Self {
        Self {
            is_shown: true,
            leaving: Some(leave_after(GREETING, cx)),
            size: Size::default(),
            tools: Bounds::default(),
            stage: Bounds::default(),
            pull: Pull::default(),
            hold: Point::default(),
        }
    }

    /// Where it is, or would be.
    fn place(&self, dock: Dock) -> Bounds<Pixels> {
        Bounds::new(self.corner(dock, self.size), self.size)
    }

    pub(super) fn is_over(&self, at: Point<Pixels>, dock: Dock) -> bool {
        self.is_shown && self.place(dock).contains(&at)
    }

    pub(super) fn hide(&mut self) {
        // Not out of a hand that has it.
        if !self.pull.is_held() {
            (self.is_shown, self.leaving) = (false, None);
        }
    }

    /// It goes by itself soon.
    pub(super) const fn is_leaving(&self) -> bool {
        self.leaving.is_some()
    }

    pub(super) fn settle(&mut self, cx: &Context<ShowWindow>) {
        self.leaving = Some(leave_after(SETTLED, cx));
    }

    pub(super) fn show(&mut self) {
        (self.is_shown, self.leaving) = (true, None);
    }
}

fn leave_after(time: Duration, cx: &Context<ShowWindow>) -> Task<()> {
    cx.spawn(async move |view, cx| {
        cx.background_executor().timer(time).await;
        let _ = view.update(cx, |view, cx| {
            view.floating.hide();
            cx.notify();
        });
    })
}

impl ShowWindow {
    /// The pointer has moved.
    pub(super) fn come_near(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if self.floating.pull.is_held() {
            return;
        }
        // A line that is drawn past it does not bring it, and it is not in the way.
        let talk = self.talk.read(cx);
        let (is_busy, dock) = (talk.hand.is_busy(), talk.desk.dock);
        let is_near = self.floating.place(dock).dilate(NEAR).contains(&at) && !is_busy;
        let floating = &mut self.floating;
        if is_near {
            floating.leaving = None;
            if !std::mem::replace(&mut floating.is_shown, true) {
                cx.notify();
            }
        } else if floating.is_shown && floating.leaving.is_none() {
            floating.leaving = Some(leave_after(STAYS, cx));
        }
    }

    /// The toolbox, unless something else fills the screen.
    pub(super) fn floating(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let pulled = self.pulled_by(window, cx);
        let talk = self.talk.read(cx);
        if matches!(talk.show.scene(), Scene::Grid { .. }) && !talk.has_speaker() {
            return None;
        }
        let dock = talk.desk.dock;
        let target = if self.floating.is_shown { 1.0 } else { 0.0 };
        let there: f32 = transition("toolbox", target, motion::fast(), window, cx);
        let away = px(8.0) * (1.0 - there);
        let this = cx.entity();
        let measure = canvas(
            move |bounds, _, cx| this.update(cx, |view, _| view.floating.size = bounds.size),
            |_, (), _, _| {},
        );
        let this = cx.entity();
        let stage = canvas(
            move |bounds, _, cx| this.update(cx, |view, _| view.floating.stage = bounds),
            |_, (), _, _| {},
        );
        let options = self.options(cx).map(|row| card(row, cx));
        let this = cx.entity();
        let tools = canvas(
            move |bounds, _, cx| this.update(cx, |view, _| view.floating.tools = bounds),
            |_, (), _, _| {},
        );
        let main = card(self.main_row(cx), cx)
            .relative()
            .child(tools.absolute().top_0().left_0().size_full());
        let both = div()
            .id("toolbox")
            .role(Role::Toolbar)
            .aria_label("Toolbox")
            .relative()
            .flex()
            .gap(space::SMALL)
            .map(|it| match dock {
                Dock::TopLeft | Dock::BottomLeft => it.items_start(),
                Dock::Top | Dock::Bottom => it.items_center(),
                Dock::TopRight | Dock::BottomRight => it.items_end(),
            })
            // What belongs to a tool is on the side of the slide, and the tools stay.
            .map(|it| {
                if dock.is_above() {
                    it.flex_col().top(pulled.y - away)
                } else {
                    it.flex_col_reverse().top(pulled.y + away)
                }
            })
            .left(pulled.x)
            .opacity(there)
            .child(measure.absolute().size_full())
            .child(main)
            .children(options)
            .test_support()
            .occlude()
            .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, _, cx| {
                view.come_near(event.position, cx);
                view.point_away(cx);
            }));
        let place = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .p(space::MEDIUM)
            .flex()
            .map(|it| {
                if dock.is_above() {
                    it.items_start()
                } else {
                    it.items_end()
                }
            })
            .map(|it| match dock {
                Dock::TopLeft | Dock::BottomLeft => it.justify_start(),
                Dock::Top | Dock::Bottom => it.justify_center(),
                Dock::TopRight | Dock::BottomRight => it.justify_end(),
            })
            .on_drag_move(cx.listener(Self::pull_toolbox))
            .child(stage.absolute().top_0().left_0().size_full())
            .when(there > 0.0, |it| it.child(both));
        Some(place.into_any_element())
    }

    fn main_row(&self, cx: &Context<Self>) -> Div {
        let talk = self.talk.clone();
        let end = word_button("end", "End", Room::Bar)
            .danger()
            .accessibility_label("End the presentation")
            .tooltip_with_action("End the presentation", &LeaveTalk, Some(TALK))
            .on_click(move |_, _, cx| talk.update(cx, Presentation::end));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::TIGHT)
            .child(Self::grip(cx))
            .child(self.steps(cx))
            .child(Self::line(cx))
            .child(self.tools(cx))
            .child(Self::line(cx))
            .child(self.views(cx).child(self.button(
                IconName::Projector,
                "Speaker view",
                &ToggleSpeakerView,
            )))
            .child(Self::line(cx))
            .child(group().child(end))
    }

    /// Moves the toolbox: dragged anywhere near a place, or with a click to the next one.
    fn grip(cx: &Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        div()
            .id("toolbox-grip")
            .role(Role::Button)
            .aria_label("Move the toolbox")
            .test_support()
            .w(px(18.0))
            .h(button::BAR)
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .cursor_grab()
            .hover(|it| it.bg(palette.hover.hsla()))
            .text_color(palette.muted.hsla())
            .child(Icon::new(IconName::GripVertical).size(px(14.0)))
            .tooltip(|window, cx| {
                Tooltip::new("Drag to another place, or click")
                    .action(&MoveToolbox, Some(TALK))
                    .build(window, cx)
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, event, _, _| view.grab_toolbox(event)),
            )
            .on_drag(Grip, |_, _, _, cx| cx.new(|_| Empty))
            .on_click(cx.listener(|view, _, window, cx| {
                view.take_keys(window, cx);
                view.talk.update(cx, |talk, cx| {
                    talk.arrange(|desk| desk.dock = desk.dock.next(), cx);
                });
            }))
            .into_any_element()
    }
}

fn card(row: Div, cx: &Context<ShowWindow>) -> Div {
    let palette = cx.strata().palette();
    row.p(px(5.0))
        .rounded(radius::FLOATING)
        .bg(palette.float.hsla())
        .text_color(palette.text.hsla())
        .border_1()
        .border_color(palette.hairline.hsla())
        .shadow_lg()
}
