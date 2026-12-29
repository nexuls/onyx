//! Words on a slide: a field at the place that was clicked, as large as they will be.

use std::sync::Arc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, Focusable as _, SharedString, Subscription, Window, div, px,
    relative,
};
use onyx_preview::{Hue, LINE, Mark, Marks, Spot, Width};

use super::commands::StopWriting;
use super::drawing::color;
use super::slide_view::SlideView;
use super::touch::Touch;

pub(super) struct Writing {
    slide: usize,
    at: Spot,
    hue: Hue,
    height: f32,
    width: Width,
    /// The words that are changed. Without them these are new.
    old: Option<Arc<Mark>>,
    input: Entity<InputState>,
    _events: Subscription,
}

impl SlideView {
    /// Whether letters go into words on the slide.
    pub(super) const fn is_writing(&self) -> bool {
        self.writing.is_some()
    }

    /// Begins new words, or goes on with those that are there.
    pub(super) fn write(&mut self, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        let slide = self.shown;
        let Some(page) = self.size(slide) else {
            return;
        };
        let talk = self.talk.read(cx);
        let old = talk.ink.words_at(slide, spot);
        let width = talk.desk.width;
        let (at, words, hue, height) = match old.as_deref() {
            Some(Mark::Text {
                at,
                words,
                hue,
                height,
                ..
            }) => (*at, words.clone(), *hue, *height),
            Some(Mark::Stroke { .. } | Mark::Shape { .. }) | None => {
                let height = width.letters(page);
                let at = Spot {
                    x: spot.x,
                    // The hand points at the middle of the line.
                    y: (spot.y - height * LINE / 2.0).max(0.0),
                };
                (at, String::new(), talk.desk.hue, height)
            }
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(words));
        window.focus(&input.focus_handle(cx), cx);
        let events = cx.subscribe_in(&input, window, |view, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => view.finish_writing(window, cx),
            // The user went on with something else, which has the keys already.
            InputEvent::Blur => view.keep_words(window, cx),
            InputEvent::Change => cx.notify(),
            InputEvent::Focus => {}
        });
        self.writing = Some(Writing {
            slide,
            at,
            hue,
            height,
            width,
            old,
            input,
            _events: events,
        });
        self.tell(cx);
    }

    pub(super) fn finish_writing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_words(window, cx);
        window.focus(&self.focus, cx);
    }

    fn keep_words(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(writing) = self.writing.take() else {
            return;
        };
        let words = writing.input.read(cx).value();
        let words = words.trim_end();
        let touch = Touch::Write {
            at: writing.at,
            length: length(&words.to_owned().into(), writing.height, window, cx),
            words: words.to_owned(),
            hue: writing.hue,
            width: writing.width,
            instead: writing.old.as_ref().map(|_| writing.at),
        };
        let slide = writing.slide;
        self.talk
            .update(cx, |talk, cx| talk.touch_on(slide, touch, cx));
        self.tell(cx);
    }

    /// Leaves everything as it was.
    fn stop_writing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.writing = None;
        window.focus(&self.focus, cx);
        self.tell(cx);
    }

    /// The window listens to other keys as long as somebody writes.
    fn tell(&self, cx: &mut Context<Self>) {
        self.talk.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    /// What is drawn, without the words that are in the field instead.
    pub(super) fn marks(&self, cx: &App) -> Marks {
        let marks = self.talk.read(cx).ink.on(self.shown);
        let changed = self.writing.as_ref().and_then(|it| it.old.as_ref());
        match changed {
            Some(old) => {
                let others = marks.iter().filter(|mark| !Arc::ptr_eq(mark, old));
                Arc::new(others.cloned().collect())
            }
            None => marks,
        }
    }

    pub(super) fn field(
        &self,
        scale: f32,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let writing = self.writing.as_ref().filter(|it| it.slide == self.shown)?;
        let letters = px(writing.height * scale);
        let words = writing.input.read(cx).value();
        let length = px(length(&words, writing.height, window, cx) * scale);
        let field = div()
            .absolute()
            // The words stay where they are when the frame goes.
            .left(px(writing.at.x * scale) - px(7.0))
            .top(px(writing.at.y * scale) - px(1.0))
            .w((length + letters * 1.5).max(letters * 5.0) + px(14.0))
            .h(letters * LINE + px(2.0))
            .px(px(6.0))
            .border_1()
            .border_dashed()
            .border_color(cx.theme().ring)
            .rounded(px(4.0))
            .cursor_text()
            .occlude()
            .text_size(letters)
            .line_height(relative(LINE))
            .text_color(color(writing.hue))
            .on_action(cx.listener(|view, _: &StopWriting, window, cx| {
                view.stop_writing(window, cx);
            }))
            .child(
                Input::new(&writing.input)
                    .appearance(false)
                    .aria_label("Words on the slide")
                    // The Kit has a height of its own for a field.
                    .min_h(letters * LINE)
                    .p(px(0.0))
                    .text_size(letters)
                    .line_height(letters * LINE)
                    .text_color(color(writing.hue)),
            );
        Some(field.into_any_element())
    }
}

/// How long words of a height are, both in points.
fn length(words: &SharedString, height: f32, window: &Window, cx: &App) -> f32 {
    // Measured at a usual size, since letters of one point are not exact.
    const USUAL: f32 = 32.0;
    let mut style = window.text_style();
    style.font_family = cx.theme().font_family.clone();
    let run = style.to_run(words.len());
    let text = window.text_system();
    let line = text.shape_line(words.clone(), px(USUAL), &[run], None);
    f32::from(line.width) * height / USUAL
}
