//! [`VisitView`]: a tab with the talk of somebody else (TLK-07).
//!
//! The `guests` slice has the connection, and the `preview` slice shows slides. This hands
//! what comes to the one that shows it, and what the guest wants back to the one that can ask.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyBinding, SharedString,
    Subscription, Task, Window, actions,
};
use onyx_core::AbsPath;
use onyx_guests::talk::{Scene, TalkState};
use onyx_guests_ui::{
    Front, SignalBanner, VisitButtons, VisitDoor, VisitEvent, VisitPanel, Visiting,
};
use onyx_preview::Shade;
use onyx_preview_ui::{GuestStand, GuestTalk, PanelPlace, Stand};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

use self::drawing::Drawing;
use self::slides::Slides;
use crate::sharing::usual_meeting_point;

mod drawing;
mod farewell;
mod slides;

actions!(
    visiting,
    [
        /// Opens a tab to see, and perhaps control, the presentation of somebody else.
        JoinPresentation
    ]
);

/// Binds the key, and says goodbye at the end. Call once at the start.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(main_key!("alt-j"), JoinPresentation, None)]);
    farewell::init(cx);
}

/// The command in words.
pub(crate) fn shortcuts() -> ShortcutGroup {
    ShortcutGroup {
        title: "Presentations of others",
        shortcuts: vec![Shortcut::new("Join a presentation", JoinPresentation)],
    }
}

/// The page of one visit after the other.
pub(crate) struct VisitView {
    /// Where the tab was opened from.
    folder: AbsPath,
    visiting: Entity<Visiting>,
    door: Entity<VisitDoor>,
    buttons: Entity<VisitButtons>,
    panel: Entity<VisitPanel>,
    slides: Slides,
    /// While the guest is in, and the first slides are known.
    talk: Option<(GuestTalk, [Subscription; 2])>,
    drawing: Drawing,
    /// Where the panel is now.
    place: Option<PanelPlace>,
    /// Shows what was told about many slides at once.
    renewing: Option<Task<()>>,
    title: SharedString,
    _events: [Subscription; 3],
}

/// The tab has another name.
pub(crate) struct TitleChanged;

impl EventEmitter<TitleChanged> for VisitView {}

/// Slides are told one after the other, and all of them together are shown after that.
const PAUSE: std::time::Duration = std::time::Duration::from_millis(60);

impl VisitView {
    pub(crate) fn new(folder: AbsPath, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let visiting = cx.new(|_| Visiting::new(usual_meeting_point()));
        farewell::note(&visiting, cx);
        Self {
            _events: [
                cx.observe_in(&visiting, window, |view, _, window, cx| {
                    view.follow(window, cx);
                }),
                cx.subscribe(&visiting, |view, _, event, cx| view.take(event, cx)),
                // The tab is closed.
                cx.on_release(|view, cx| farewell::end(&view.visiting, cx)),
            ],
            folder,
            door: cx.new(|cx| VisitDoor::new(visiting.clone(), window, cx)),
            buttons: cx.new(|cx| VisitButtons::new(visiting.clone(), cx)),
            panel: cx.new(|cx| VisitPanel::new(visiting.clone(), cx)),
            visiting,
            slides: Slides::default(),
            talk: None,
            drawing: Drawing::default(),
            place: None,
            renewing: None,
            title: title(None),
        }
    }

    pub(crate) const fn folder(&self) -> &AbsPath {
        &self.folder
    }

    /// Whose talk it is, once that is known.
    pub(crate) fn title(&self) -> SharedString {
        self.title.clone()
    }

    pub(crate) const fn visiting(&self) -> &Entity<Visiting> {
        &self.visiting
    }

    /// Whether the guest sees the slides now.
    const fn is_in(&self) -> bool {
        self.talk.is_some()
    }

    /// Whether what belongs on the screen is there.
    #[cfg(test)]
    pub(crate) fn is_settled(&self, cx: &App) -> bool {
        let talk = self.talk.as_ref();
        self.renewing.is_none() && talk.is_none_or(|(talk, _)| talk.is_settled(cx))
    }

    /// The talk stands somewhere else, the guest is let in, or the visit is over.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let had_keys = self.focus_handle(cx).contains_focused(window, cx);
        let was_in = self.is_in();
        let state = self.visiting.read(cx).state().cloned();
        let title = title(state.as_ref());
        if self.title != title {
            self.title = title;
            cx.emit(TitleChanged);
        }
        if let Some(state) = state {
            let is_new = self.slides.turn_to(state.shown().view);
            self.show(is_new, cx);
        } else {
            (self.talk, self.place) = (None, None);
        }
        if was_in != self.is_in() {
            // Only the tab of whoever looks here takes the keys along.
            if had_keys {
                window.focus(&self.focus_handle(cx), cx);
            }
            cx.notify();
        }
    }

    /// Something about the slides has come.
    fn take(&mut self, event: &VisitEvent, cx: &mut Context<Self>) {
        match event {
            VisitEvent::Began => {
                self.slides = Slides::default();
                (self.talk, self.place, self.renewing) = (None, None, None);
                cx.notify();
            }
            VisitEvent::Described(slide) => {
                if self.slides.describe(slide) && self.renewing.is_none() {
                    self.renewing = Some(cx.spawn(async move |view, cx| {
                        cx.background_executor().timer(PAUSE).await;
                        // Fails when the tab was closed meanwhile.
                        let _ = view.update(cx, |view, cx| {
                            view.renewing = None;
                            view.slides.renew();
                            view.show(true, cx);
                        });
                    }));
                }
            }
            VisitEvent::Drawn => self.show_drawings(cx),
            VisitEvent::Picture(picture) => {
                self.slides.take(picture);
                self.count(cx);
                if let Some((talk, _)) = &self.talk {
                    talk.refresh(cx);
                }
            }
        }
    }

    /// Shows what everybody sees, with other slides if they are new.
    fn show(&mut self, has_new_slides: bool, cx: &mut Context<Self>) {
        let (Some(now), Some(slides)) = (self.stand(cx), self.slides.received()) else {
            return;
        };
        match &self.talk {
            None => {
                let talk = GuestTalk::begin(slides, now, cx);
                let hand = [talk.on_wish(cx, Self::wish), talk.on_touch(cx, Self::touch)];
                let button = AnyView::from(self.buttons.clone());
                talk.handle().set_button(button, cx);
                let banner = cx.new(|cx| SignalBanner::of_visit(self.visiting.clone(), cx));
                talk.handle().set_banner(AnyView::from(banner), cx);
                self.talk = Some((talk, hand));
                self.drawing = Drawing::default();
                self.show_drawings(cx);
                cx.notify();
            }
            Some((talk, _)) if has_new_slides => talk.renew(slides, now, cx),
            Some((talk, _)) => talk.follow(now, cx),
        }
        self.count(cx);
        self.arrange(cx);
    }

    /// Where the talk stands, as the `preview` slice says it.
    fn stand(&self, cx: &App) -> Option<GuestStand> {
        let visiting = self.visiting.read(cx);
        let state = visiting.state()?;
        let view = state.shown().view;
        Some(GuestStand {
            stand: Stand {
                slide: usize::try_from(view.slide()).ok()?,
                empty: match view.scene() {
                    Scene::Slide => None,
                    Scene::Black => Some(Shade::Black),
                    Scene::White => Some(Shade::White),
                },
            },
            passed: visiting.time(cx.background_executor().now())?,
            is_running: state.time().is_running,
            has_control: visiting.has_control(),
            may_draw: visiting.may_draw(),
        })
    }

    /// The guest would like everybody to see this.
    fn wish(&mut self, stand: Stand, cx: &mut Context<Self>) {
        let Ok(slide) = u32::try_from(stand.slide) else {
            return;
        };
        let scene = match stand.empty {
            None => Scene::Slide,
            Some(Shade::Black) => Scene::Black,
            Some(Shade::White) => Scene::White,
        };
        self.visiting.update(cx, |it, cx| it.want(slide, scene, cx));
    }

    /// Tells how many slides are here.
    fn count(&self, cx: &mut Context<Self>) {
        if let Some(slides) = self.slides.received() {
            let (loaded, count) = (slides.loaded(), slides.count());
            self.visiting
                .update(cx, |it, cx| it.set_loaded(loaded, count, cx));
        }
    }

    /// The tabs of the panel stand above the notes, or its list instead of them.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        let visiting = self.visiting.read(cx);
        let place = match visiting.front() {
            Front::Guests => PanelPlace::InsteadOfNotes,
            Front::Notes if visiting.is_troubled(cx.background_executor().now()) => {
                PanelPlace::Urgent
            }
            Front::Notes => PanelPlace::AboveNotes,
        };
        let Some((talk, _)) = self.talk.as_ref().filter(|_| self.place != Some(place)) else {
            return;
        };
        self.place = Some(place);
        let panel = AnyView::from(self.panel.clone());
        talk.handle().set_panel(Some((panel, place)), cx);
    }
}

/// Whoever has typed no name is called "Host", which says nothing in a tab.
fn title(state: Option<&TalkState>) -> SharedString {
    match state.map(|it| it.host().as_str()) {
        None => "Join a presentation".into(),
        Some("Host") => "Presentation".into(),
        Some(name) => format!("Presentation of {name}").into(),
    }
}

impl Focusable for VisitView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.talk {
            Some((talk, _)) => talk.focus(cx),
            None => self.door.focus_handle(cx),
        }
    }
}

impl Render for VisitView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match &self.talk {
            Some((talk, _)) => talk.view().into_any_element(),
            None => self.door.clone().into_any_element(),
        }
    }
}
