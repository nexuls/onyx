//! Which tool is in the hand, and what somebody at this computer does with it.

use gpui_kit::{BorrowAppContext as _, Context, Global};
use onyx_preview::{Desk, Form, Spot, Strip, Tool};

use super::Presentation;
use super::hand::Hand;
use super::touch::{Brush, Touch};
use super::windows::Part;

/// How far the eraser reaches, as a part of the shorter side of a slide.
const REACH: f32 = 0.02;

/// The choices of the last talk, until Onyx is closed.
#[derive(Default)]
struct LastDesk(Desk);

impl Global for LastDesk {}

pub(super) fn last_desk(cx: &gpui_kit::App) -> Desk {
    cx.try_global::<LastDesk>()
        .map_or_default(|LastDesk(desk)| *desk)
}

impl Presentation {
    /// Takes a tool, or puts it away if it is in the hand already.
    pub(super) fn take(&mut self, tool: Tool, cx: &mut Context<Self>) {
        let tool = if self.hand.tool == tool {
            Tool::Pointer
        } else {
            tool
        };
        self.hold(tool, cx);
    }

    pub(super) fn hold(&mut self, tool: Tool, cx: &mut Context<Self>) {
        let tool = if self.role.may_draw() {
            tool
        } else {
            Tool::Pointer
        };
        self.lift(cx);
        if self.hand.tool == Tool::Laser && self.hand.at.is_some() {
            self.touch(Touch::Point(None), cx);
        }
        self.hand = Hand::with(tool);
        cx.notify();
    }

    /// Takes the shapes, or the next one of them.
    pub(super) fn take_shape(&mut self, cx: &mut Context<Self>) {
        if self.hand.tool == Tool::Shape {
            self.arrange(|desk| desk.shape = desk.shape.next(), cx);
        } else {
            self.hold(Tool::Shape, cx);
        }
    }

    /// Changes the colour, the place of the toolbox and the like, also for the next talk.
    pub(super) fn arrange(&mut self, change: impl FnOnce(&mut Desk), cx: &mut Context<Self>) {
        let before = self.desk;
        change(&mut self.desk);
        if self.desk != before {
            let desk = self.desk;
            cx.update_default_global(|last: &mut LastDesk, _| last.0 = desk);
            cx.notify();
        }
    }

    /// Where one of the views has small pictures of all slides.
    pub(super) const fn strip(&self, part: Part) -> Strip {
        if !self.role.may_choose() {
            return Strip::Hidden;
        }
        match part {
            Part::Audience => self.desk.strip_for_all,
            Part::Speaker => self.desk.strip,
        }
    }

    pub(super) fn put_strip(&mut self, part: Part, strip: Strip, cx: &mut Context<Self>) {
        self.arrange(
            |desk| match part {
                Part::Audience => desk.strip_for_all = strip,
                Part::Speaker => desk.strip = strip,
            },
            cx,
        );
    }

    /// How far the eraser reaches on a slide, in points.
    pub(super) fn reach(&self, slide: usize) -> f32 {
        let page = self.deck.pages().get(slide);
        page.map_or(1.0, |page| page.width.min(page.height) * REACH)
    }

    /// The pointer is somewhere on the slide, or not on it any more.
    pub(super) fn point(&mut self, at: Option<Spot>, cx: &mut Context<Self>) {
        if self.hand.at == at {
            return;
        }
        match self.hand.tool {
            Tool::Laser => self.touch(Touch::Point(at), cx),
            Tool::Eraser => {
                self.hand.at = at;
                cx.notify();
            }
            Tool::Pointer | Tool::Pen | Tool::Text | Tool::Shape => {}
        }
    }

    /// The button goes down on the slide. Words are begun by the window that they are typed in.
    pub(super) fn press(&mut self, at: Spot, cx: &mut Context<Self>) {
        let Desk {
            hue, width, shape, ..
        } = self.desk;
        let brush = match self.hand.tool {
            Tool::Pen => Brush::Pen(hue, width),
            Tool::Shape => Brush::Shape(shape, hue, width),
            Tool::Eraser => Brush::Eraser,
            Tool::Pointer | Tool::Laser | Tool::Text => return,
        };
        self.touch(Touch::Press(brush, at), cx);
    }

    /// The hand goes on with the button held down.
    pub(super) fn pull(&mut self, to: Spot, form: Form, cx: &mut Context<Self>) {
        if self.hand.is_busy() {
            self.touch(Touch::Pull(vec![to], form), cx);
        }
    }

    /// The button is up. What was drawn stays.
    pub(super) fn lift(&mut self, cx: &mut Context<Self>) {
        if self.hand.is_busy() {
            self.touch(Touch::Lift, cx);
        }
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        self.lift(cx);
        self.touch(Touch::Undo, cx);
    }

    pub(super) fn redo(&mut self, cx: &mut Context<Self>) {
        self.lift(cx);
        self.touch(Touch::Redo, cx);
    }

    pub(super) fn clear_slide(&mut self, cx: &mut Context<Self>) {
        self.lift(cx);
        self.touch(Touch::Clear, cx);
    }

    pub(super) fn clear_all(&mut self, cx: &mut Context<Self>) {
        self.lift(cx);
        self.touch(Touch::ClearAll, cx);
    }
}
