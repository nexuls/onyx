//! The window with the slides: opens it, brings it to the front, and moves it to another
//! screen. The speaker needs none, since that view is in a tab.

use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Bounds, Context, DisplayId, Subscription, WindowBounds, WindowOptions,
    px, size,
};

use super::talk_view::TalkView;
use super::{Presentation, TalkStep};

/// Whom a view of the talk is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Part {
    /// Everybody, in a window that usually fills a screen.
    #[default]
    Audience,
    /// In the tab that the talk was started from.
    Speaker,
}

impl Presentation {
    pub(super) fn follow_windows(cx: &Context<Self>) -> Subscription {
        let this = cx.weak_entity();
        cx.on_window_closed(move |cx, closed| {
            let _ = this.update(cx, |this, cx| {
                let is_mine = |window: AnyWindowHandle| window.window_id() == closed;
                let stage = this.role.stage();
                if stage.is_some_and(|it| it.slides.is_some_and(is_mine) || is_mine(it.opener)) {
                    this.end(cx);
                }
            });
        })
    }

    /// Opens the slides on a screen. Those that are open already go when the new ones are
    /// there, so that the audience never sees the desktop.
    pub(super) fn open_slides(&self, display: Option<DisplayId>, cx: &Context<Self>) {
        let normal = Bounds::centered(display, size(px(1120.0), px(700.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Fullscreen(normal)),
            display_id: display,
            window_min_size: Some(size(px(480.0), px(320.0))),
            app_id: Some("onyx".into()),
            // The speaker works in the other window, and the slides must not wait for that.
            inactive_frame_interval: None,
            ..TitleBar::window_options()
        };
        let Some(stage) = self.role.stage() else {
            return;
        };
        let is_elsewhere = display.is_some() && display != stage.home;
        cx.spawn(async move |this, cx| {
            let Some(talk) = this.upgrade() else {
                return;
            };
            let opening = cx.update(|cx| {
                gpui_kit::open_window(options, cx, move |window, cx| {
                    cx.new(|cx| TalkView::for_all(talk, window, cx))
                })
            });
            let opened = opening.await;
            let _ = this.update(cx, |this, cx| match (opened, this.role.stage_mut()) {
                (Ok((window, _)), Some(stage)) if !this.is_over => {
                    if let Some(before) = stage.slides.replace(window) {
                        close(before, cx);
                    }
                    if is_elsewhere {
                        // The keys stay with the speaker, who sees both.
                        to_front(stage.opener, cx);
                    }
                    cx.notify();
                }
                (Ok((window, _)), _) => close(window, cx),
                (Err(error), _) => {
                    log::error!("no window for a presentation: {error:#}");
                    if this.slides().is_none() {
                        this.end(cx);
                    }
                }
            });
        })
        .detach();
    }

    /// The window with the slides, once it is open.
    pub(super) fn slides(&self) -> Option<AnyWindowHandle> {
        self.role.stage()?.slides
    }

    /// Brings the slides to the front.
    pub(crate) fn show_slides(&self, cx: &mut App) {
        if let Some(window) = self.slides() {
            to_front(window, cx);
        }
    }

    /// From the slides to the tab of the speaker, or the other way round. Only the app can
    /// find the tab.
    pub(super) fn go_across(&self, from: Part, cx: &mut Context<Self>) {
        match from {
            Part::Audience => cx.emit(TalkStep::SpeakerWanted),
            Part::Speaker => self.show_slides(cx),
        }
    }

    /// Whether there is another screen that the slides could go to.
    pub(super) fn has_choice(cx: &App) -> bool {
        cx.displays().len() > 1
    }

    /// Moves the slides to the next screen, for when they came up on the wrong one.
    pub(super) fn move_slides(&self, cx: &mut Context<Self>) {
        let Some(window) = self.slides() else {
            return;
        };
        let this = cx.weak_entity();
        // The window may be busy with the key that has led here.
        cx.defer(move |cx| {
            let now = window.update(cx, |_, window, cx| window.display(cx).map(|it| it.id()));
            let now = now.ok().flatten();
            let screens: Vec<_> = cx.displays().into_iter().map(|it| it.id()).collect();
            let place = screens.iter().position(|it| Some(*it) == now);
            let next = place.map_or(0, |place| (place + 1) % screens.len());
            if screens.len() > 1 {
                let _ = this.update(cx, |this, cx| this.open_slides(Some(screens[next]), cx));
            }
        });
    }

    /// Lets the slides fill their screen, or makes them a window that can be moved by hand.
    pub(super) fn toggle_full(&self, cx: &mut App) {
        let Some(window) = self.slides() else {
            return;
        };
        cx.defer(move |cx| {
            // Fails if it is closed already.
            let _ = window.update(cx, |_, window, _| window.toggle_fullscreen());
        });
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
