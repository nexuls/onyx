//! Draws the picture, or what stands for it, with everything that lies over it.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Bounds, Context, Div, ImageSource, MouseButton, ObjectFit, Pixels, Point, Role,
    SharedString, Window, black, canvas, div, img, point, px, size, white,
};
use onyx_player::{Film, State};
use onyx_ui::tokens::{space, text};

use super::cover::IN_CORNER;
use super::{Content, Extent, PlayerView};
use crate::actions::CONTEXT;

/// The file ends before the film does.
const BREAKS_OFF: &str = "The file ends here. It is damaged, or not complete yet.";

impl Render for PlayerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_screen(window, cx);
        let this = cx.entity();
        let measure = canvas(
            move |bounds, window, cx| {
                this.update(cx, |view, cx| view.measured(bounds, window, cx));
            },
            |_, (), _, _| {},
        );
        let stage = div()
            .id("film")
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
            .child(self.stage());
        let view = div()
            .id("player")
            .role(Role::Group)
            .aria_label(self.label())
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .test_support()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(black())
            .text_color(white())
            .on_mouse_move(cx.listener(Self::mouse_moved))
            .child(measure.absolute().size_full())
            .child(stage)
            .children(self.words(window, cx))
            .children(self.sign(window, cx))
            .children(self.stats_panel(cx))
            .child(self.controls(window, cx))
            .children(self.cut_sign())
            .children(self.hurry_sign());
        Self::with_commands(view, cx)
    }
}

impl PlayerView {
    /// For people who cannot see it, and for tests.
    fn label(&self) -> SharedString {
        let state = match self.player().map(onyx_player::Player::state) {
            Some(State::Playing) => "playing",
            Some(State::Waiting) => "waiting",
            Some(State::Paused) => "paused",
            Some(State::Ended) => "ended",
            Some(State::Cut) => "breaks off",
            Some(State::Failed) => "not playable",
            None => "opening",
        };
        format!("{}, {state}", self.title()).into()
    }

    fn stage(&self) -> AnyElement {
        if let Some(words) = self.problem() {
            return Self::message(IconName::Film, words, None).into_any_element();
        }
        if let Some(picture) = self.picture() {
            let place = self.place_of_picture();
            // Never by its own proportions, which would make a high one higher than its room.
            let picture = img(ImageSource::Render(picture))
                .absolute()
                .left(place.origin.x)
                .top(place.origin.y)
                .w(place.size.width)
                .h(place.size.height)
                .object_fit(ObjectFit::Fill);
            return picture.into_any_element();
        }
        match &self.content {
            Content::Playing(player) if player.state() == State::Cut && !self.is_song() => {
                Self::message(IconName::Film, BREAKS_OFF.into(), None).into_any_element()
            }
            Content::Playing(player) if player.film().vision.is_none() => {
                self.song(player.film()).into_any_element()
            }
            // Black, and after a moment a sign that something goes on.
            Content::Playing(_)
            | Content::Reading { .. }
            | Content::Known(_)
            | Content::Failed(_) => middle()
                .child(Spinner::new().with_size(Size::Large).color(white()))
                .into_any_element(),
        }
    }

    /// In the middle of the room, as large as that allows. The pixels that are there may be of
    /// another size, while a new one is on its way.
    pub(super) fn place_of_picture(&self) -> Bounds<Pixels> {
        let room = self.room.size;
        let vision = self.player().and_then(|it| it.film().vision.as_ref());
        let Some(whole) = vision.map(|vision| vision.size) else {
            return Bounds::new(Point::default(), room);
        };
        #[expect(clippy::cast_precision_loss, reason = "no film has millions of pixels")]
        let (width, height) = (whole.width() as f32, whole.height() as f32);
        let scale = (f32::from(room.width) / width).min(f32::from(room.height) / height);
        let taken = size(px(width * scale), px(height * scale));
        let beside = point(room.width - taken.width, room.height - taken.height);
        Bounds::new(beside * 0.5, taken)
    }

    fn song(&self, film: &Film) -> Div {
        let maker = match (&film.artist, &film.album) {
            (Some(artist), Some(album)) => Some(format!("{artist} · {album}")),
            (Some(one), None) | (None, Some(one)) => Some(one.clone()),
            (None, None) => None,
        };
        let maker = maker.map(SharedString::from);
        if self.extent == Extent::Small {
            // Its name stands above, and there is no room for both a cover and words.
            let seen = match self.cover() {
                Some(cover) => cover.into_any_element(),
                None => faint(IconName::Music).into_any_element(),
            };
            return middle().p(space::SMALL).pb(IN_CORNER).child(seen);
        }
        match self.cover() {
            // Higher than the middle, or the controls would lie on the words.
            Some(cover) => Self::told(cover, self.title(), maker).pb(px(96.0)),
            None => Self::message(IconName::Music, self.title(), maker),
        }
    }

    fn message(icon: IconName, words: SharedString, below: Option<SharedString>) -> Div {
        Self::told(faint(icon), words, below)
    }

    /// Something to see, with words below it.
    fn told(seen: impl IntoElement, words: SharedString, below: Option<SharedString>) -> Div {
        middle()
            .child(seen)
            .child(
                div()
                    .id("player-message")
                    .role(Role::Status)
                    .aria_label(words.clone())
                    .test_support()
                    .max_w_full()
                    .text_center()
                    .child(words),
            )
            .children(below.map(|below| {
                div()
                    .text_size(text::SMALL)
                    .text_color(white().opacity(0.7))
                    .child(below)
            }))
    }

    /// Says why it goes so fast.
    fn hurry_sign(&self) -> Option<Div> {
        self.is_hurried().then(|| {
            let icon = Icon::new(IconName::FastForward).size(px(14.0));
            at_top(space::MEDIUM, bubble().child("2×").child(icon))
        })
    }

    /// Says why it stands still, as long as it does. Without a picture that is on the stage.
    fn cut_sign(&self) -> Option<Div> {
        let is_cut = self.player()?.state() == State::Cut;
        let has_place = self.picture().is_some() || self.is_song();
        (is_cut && has_place).then(|| {
            let words = bubble()
                .id("breaks-off")
                .role(Role::Status)
                .aria_label(BREAKS_OFF)
                .test_support()
                .child(BREAKS_OFF);
            // Below the title.
            at_top(px(52.0), words)
        })
    }
}

fn bubble() -> Div {
    div()
        .flex()
        .items_center()
        .gap(space::TIGHT)
        .px(px(12.0))
        .py(px(5.0))
        .rounded_full()
        .bg(black().opacity(0.65))
        .text_size(text::SMALL)
}

fn at_top(top: Pixels, shown: impl IntoElement) -> Div {
    div()
        .absolute()
        .top(top)
        .left_0()
        .w_full()
        .px(space::MEDIUM)
        .flex()
        .justify_center()
        .child(shown)
}

fn faint(icon: IconName) -> Icon {
    let icon = Icon::new(icon).size(px(56.0));
    icon.text_color(white().opacity(0.5))
}

fn middle() -> Div {
    div()
        .size_full()
        .p(space::LARGE)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(space::SMALL)
}
