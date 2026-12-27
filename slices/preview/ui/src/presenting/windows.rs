//! The windows of a talk: which there are, and for whom each one is.

use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Bounds, Context, DisplayId, Subscription, WindowBounds, WindowOptions,
    px, size,
};

use super::Presentation;
use super::window::ShowWindow;

/// Whom a window is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Audience,
    Speaker,
}

impl Part {
    const fn other(self) -> Self {
        match self {
            Self::Audience => Self::Speaker,
            Self::Speaker => Self::Audience,
        }
    }
}

impl Presentation {
    pub(super) fn follow_windows(cx: &Context<Self>) -> Subscription {
        let this = cx.weak_entity();
        cx.on_window_closed(move |cx, closed| {
            let _ = this.update(cx, |this, cx| {
                let mine = this.windows.iter();
                let part = mine
                    .clone()
                    .find(|(window, _)| window.window_id() == closed)
                    .map(|(_, part)| this.now(*part));
                this.windows.retain(|(it, _)| it.window_id() != closed);
                if part == Some(Part::Audience) || this.opener.window_id() == closed {
                    this.end(cx);
                }
                cx.notify();
            });
        })
    }

    pub(super) fn open(&self, part: Part, display: Option<DisplayId>, cx: &Context<Self>) {
        let normal = Bounds::centered(display, size(px(1120.0), px(700.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(match part {
                Part::Audience => WindowBounds::Fullscreen(normal),
                Part::Speaker => WindowBounds::Windowed(normal),
            }),
            display_id: display,
            window_min_size: Some(size(px(480.0), px(320.0))),
            app_id: Some("onyx".into()),
            ..TitleBar::window_options()
        };
        // The one that the window has as long as nothing is swapped.
        let part = self.now(part);
        cx.spawn(async move |this, cx| {
            let Some(model) = this.upgrade() else {
                return;
            };
            let opening = cx.update(|cx| {
                gpui_kit::open_window(options, cx, move |window, cx| {
                    cx.new(|cx| ShowWindow::new(model, part, window, cx))
                })
            });
            let opened = opening.await;
            let _ = this.update(cx, |this, cx| match opened {
                Ok((window, _)) if this.is_over => close(window, cx),
                Ok((window, _)) => {
                    this.windows.push((window, part));
                    if this.now(part) == Part::Speaker {
                        // Some desktops leave it behind the slides, which fill the screen.
                        to_front(window, cx);
                    }
                    cx.notify();
                }
                Err(error) => {
                    log::error!("no window for a presentation: {error:#}");
                    if this.now(part) == Part::Audience {
                        this.end(cx);
                    }
                }
            });
        })
        .detach();
    }

    /// The part of a window now, or the other way round.
    pub(super) const fn now(&self, part: Part) -> Part {
        if self.is_swapped { part.other() } else { part }
    }

    pub(super) fn window(&self, wanted: Part) -> Option<AnyWindowHandle> {
        let mut windows = self.windows.iter();
        windows
            .find(|(_, part)| self.now(*part) == wanted)
            .map(|(window, _)| *window)
    }

    pub(super) fn has_speaker(&self) -> bool {
        self.window(Part::Speaker).is_some()
    }

    /// Brings the slides to the front.
    pub(crate) fn activate(&self, cx: &mut App) {
        if let Some(window) = self.window(Part::Audience) {
            to_front(window, cx);
        }
    }

    /// Opens the view for the speaker, or closes it.
    pub(super) fn toggle_speaker(&mut self, cx: &mut Context<Self>) {
        match self.window(Part::Speaker) {
            Some(window) => close(window, cx),
            None => self.open(Part::Speaker, self.home, cx),
        }
    }

    /// The windows change their parts, for when each is on the wrong screen. Not every
    /// system lets an app choose the screen.
    pub(super) fn swap(&mut self, cx: &mut Context<Self>) {
        if self.windows.len() > 1 {
            self.is_swapped = !self.is_swapped;
            cx.notify();
        }
    }
}

/// Closes a window that may be busy with the event that has led here.
pub(super) fn close(window: AnyWindowHandle, cx: &mut App) {
    cx.defer(move |cx| {
        // Fails if it is closed already.
        let _ = window.update(cx, |_, window, _| window.remove_window());
    });
}

fn to_front(window: AnyWindowHandle, cx: &mut App) {
    cx.defer(move |cx| {
        let _ = window.update(cx, |_, window, _| window.activate_window());
    });
}
