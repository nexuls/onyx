//! Subtitles: which are shown, and how they are read and drawn (PLY-05).

use std::time::Duration;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, FontStyle, FontWeight, HighlightStyle, Pixels, Role, SharedString,
    StyledText, Task, UnderlineStyle, Window, black, div, px, white,
};
use onyx_player::{
    Cue, Habits, Script, Side, Source, SubtitleFile, Subtitles, decoder, subtitles_beside,
};
use onyx_ui::tokens::motion;

use super::PlayerView;
use super::sign::Sign;
use crate::habits;
use crate::languages::{language, track_name};

/// How often is looked for new words, while they are read.
const PAUSE: Duration = Duration::from_millis(50);

/// The controls are so high, and the title above.
const CONTROLS: Pixels = px(76.0);
const TITLE: Pixels = px(48.0);

#[derive(Default)]
pub(super) struct Words {
    /// Files beside the film.
    beside: Vec<SubtitleFile>,
    looking: Option<Task<()>>,
    pub(super) chosen: Option<Source>,
    /// Nothing if they are pictures, which are part of the film then.
    read: Option<Subtitles>,
    gathering: Option<Task<()>>,
}

/// One that can be chosen.
pub(super) struct Choice {
    pub(super) source: Source,
    pub(super) name: SharedString,
    /// The letters for its language.
    letters: Option<String>,
}

impl PlayerView {
    /// Looks for files beside the film, and then shows what the user likes to have.
    pub(super) fn look_for_words(&mut self, cx: &Context<Self>) {
        let path = self.path.clone();
        let beside = cx.background_spawn(async move { subtitles_beside(&path) });
        self.words.looking = Some(cx.spawn(async move |view, cx| {
            let beside = beside.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                view.words.beside = beside;
                if view.words.chosen.is_none() && habits::now(cx).has_words {
                    view.show_words(view.best_words(cx), cx);
                }
                cx.notify();
            });
        }));
    }

    /// Everything that can be shown, those in the film first.
    pub(super) fn choices(&self) -> Vec<Choice> {
        let film = self.player().map(onyx_player::Player::film);
        let inside = film
            .into_iter()
            .flat_map(|film| film.subtitles.iter().enumerate());
        let inside = inside.map(|(at, track)| {
            let name = track_name(track.title.as_deref(), track.language.as_deref());
            Choice {
                source: Source::Inside(at),
                name: name
                    .unwrap_or_else(|| format!("Subtitles {}", at + 1))
                    .into(),
                letters: track.language.clone(),
            }
        });
        let beside = self.words.beside.iter().map(|file| {
            let name = file.name.as_deref().map(language);
            Choice {
                source: Source::Beside(file.path.clone()),
                name: format!("{} (own file)", name.unwrap_or("Subtitles")).into(),
                letters: file.name.clone(),
            }
        });
        inside.chain(beside).collect()
    }

    /// In the language that was chosen last, or else the first ones.
    fn best_words(&self, cx: &gpui_kit::App) -> Option<Source> {
        let wanted = habits::now(cx).language;
        let is_wanted = |choice: &Choice| {
            let name = choice.letters.as_deref().map(language);
            name.is_some() && name == wanted.as_deref()
        };
        let mut choices = self.choices();
        let at = choices.iter().position(is_wanted).unwrap_or(0);
        (at < choices.len()).then(|| choices.swap_remove(at).source)
    }

    pub(super) fn toggle_words(&mut self, cx: &mut Context<Self>) {
        let (source, sign) = match (&self.words.chosen, self.best_words(cx)) {
            (Some(_), _) => (None, Sign::WordsOff),
            (None, Some(source)) => (Some(source), Sign::WordsOn),
            (None, None) => return self.show_sign(Sign::NoWords, cx),
        };
        habits::change(cx, |habits| habits.has_words = source.is_some());
        self.show_words(source, cx);
        self.show_sign(sign, cx);
    }

    /// The user takes one from the menu, or none.
    pub(super) fn choose_words(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        let choice = at.and_then(|at| self.choices().into_iter().nth(at));
        habits::change(cx, |habits| {
            habits.has_words = choice.is_some();
            if let Some(letters) = choice.as_ref().and_then(|it| it.letters.as_deref()) {
                habits.language = Some(language(letters).to_owned());
            }
        });
        self.show_words(choice.map(|it| it.source), cx);
    }

    fn show_words(&mut self, source: Option<Source>, cx: &mut Context<Self>) {
        let Some(player) = self.player() else {
            return;
        };
        let film = std::sync::Arc::clone(player.film());
        let burnt = match &source {
            Some(Source::Inside(at)) => film
                .subtitles
                .get(*at)
                .filter(|track| track.script == Script::Pictures)
                .map(|_| *at),
            Some(Source::Beside(_)) | None => None,
        };
        self.act(cx, |player| player.set_burnt(burnt));
        let is_read = burnt.is_none();
        let read = source.clone().filter(|_| is_read).zip(decoder());
        self.words.read =
            read.map(|(source, decoder)| Subtitles::read(decoder, &self.path, &film, source));
        self.words.chosen = source;
        self.words.gathering = self.words.read.is_some().then(|| Self::gather(cx));
    }

    /// Closes the file with subtitles too.
    pub(super) fn close_words(&mut self) {
        (self.words.read, self.words.gathering) = (None, None);
    }

    /// Reads them again, if they were closed.
    pub(super) fn open_words(&mut self, cx: &mut Context<Self>) {
        if self.words.read.is_none() && self.words.chosen.is_some() {
            self.show_words(self.words.chosen.clone(), cx);
        }
    }

    fn gather(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            loop {
                let is_going = view.update(cx, |view, cx| {
                    let read = view.words.read.as_mut();
                    let is_going = read.is_some_and(Subtitles::gather);
                    // While the film stands still, nothing else draws them.
                    cx.notify();
                    is_going
                });
                // Fails when the view is gone.
                if !is_going.unwrap_or(false) {
                    return;
                }
                cx.background_executor().timer(PAUSE).await;
            }
        })
    }

    /// The words for this moment.
    pub(super) fn cues(&self) -> impl Iterator<Item = &Cue> {
        let read = self.words.read.as_ref().zip(self.player());
        read.into_iter()
            .flat_map(|(read, player)| read.at(player.place()))
    }

    /// Draws them, above the controls while those are there.
    pub(super) fn words(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let room = self.room.size;
        let (has_controls, has_title) = (self.has_controls(), self.has_title());
        let edge = room.height * 0.05;
        let below = if has_controls {
            edge.max(CONTROLS)
        } else {
            edge
        };
        let above = if has_controls && has_title {
            edge.max(TITLE)
        } else {
            edge
        };
        let below = transition("words-below", below, motion::fast(), window, cx);
        let above = transition("words-above", above, motion::fast(), window, cx);
        let look = habits::now(cx);
        // The same part of the picture in a small and in a large room.
        let size =
            (room.height * 0.045).max(px(13.0)).min(px(64.0)) * percent(look.words_size.get());
        let on_side = |side: Side| {
            let cues: Vec<_> = self.cues().filter(|cue| cue.side == side).collect();
            if cues.is_empty() {
                return None;
            }
            let lines = cues
                .into_iter()
                .enumerate()
                .map(|(at, cue)| line(at, cue, &look));
            let place = div()
                .absolute()
                .left_0()
                .w_full()
                .px(room.width * 0.05)
                .flex()
                .flex_col()
                .items_center()
                .gap(px(3.0))
                .text_size(size)
                .line_height(size * 1.35)
                .children(lines.collect::<Vec<_>>());
            Some(match side {
                Side::Below => place.bottom(below).into_any_element(),
                Side::Above => place.top(above).into_any_element(),
            })
        };
        [Side::Above, Side::Below]
            .into_iter()
            .filter_map(on_side)
            .collect()
    }
}

#[allow(clippy::cast_precision_loss, reason = "at most a few hundred")]
fn percent(hundredths: u32) -> f32 {
    hundredths as f32 / 100.0
}

fn line(at: usize, cue: &Cue, look: &Habits) -> impl IntoElement + use<> {
    let (mut words, mut looks) = (String::new(), Vec::new());
    for run in &cue.runs {
        let from = words.len();
        words.push_str(&run.text);
        let style = HighlightStyle {
            font_weight: run.is_bold.then_some(FontWeight::BOLD),
            font_style: run.is_italic.then_some(FontStyle::Italic),
            underline: run.is_underlined.then(|| UnderlineStyle {
                thickness: px(1.0),
                ..UnderlineStyle::default()
            }),
            ..HighlightStyle::default()
        };
        looks.push((from..words.len(), style));
    }
    let words = SharedString::from(words);
    let text = StyledText::new(words.clone()).with_highlights(looks.clone());
    // Without a ground, white letters need something dark to stand on.
    let shadow = (look.ground.get() < 50).then(|| {
        let shadow = StyledText::new(words.clone()).with_highlights(looks);
        // Just as wide as the words, so that its lines end at the same places.
        let place = div().absolute().top(px(1.5)).left(px(1.5)).size_full();
        place.text_color(black().opacity(0.9)).child(shadow)
    });
    div()
        .id(("subtitles", at))
        .role(Role::Status)
        .aria_label(words)
        .test_support()
        .relative()
        .max_w_full()
        .px(px(8.0))
        .rounded(px(4.0))
        .bg(black().opacity(percent(look.ground.get())))
        .text_center()
        .child(
            div().relative().children(shadow).child(
                div()
                    .relative()
                    .text_color(white().opacity(percent(look.letters.get())))
                    .child(text),
            ),
        )
}
