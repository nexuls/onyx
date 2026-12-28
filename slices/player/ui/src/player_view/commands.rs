//! What each key does.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Window};
use onyx_player::AtEnd;
use onyx_player::{Habits, Speed, Volume, Way};

use super::sign::Sign;
use super::{Extent, PlayerEvent, PlayerView};
use crate::actions::{
    ChooseSpeed, ChooseSubtitles, ChooseTrack, Faster, GoToBeginning, GoToEnd, GoToTenth,
    LargerSubtitles, LeaveLarge, LongBack, LongOn, Louder, NextChapter, NextFile, NextPicture,
    PreviousChapter, PreviousFile, PreviousPicture, Quieter, ShortBack, ShortOn, Slower,
    SmallerSubtitles, ToggleEven, ToggleFullScreen, ToggleNext, TogglePlay, ToggleRepeat,
    ToggleSmall, ToggleSound, ToggleStats, ToggleSubtitles, ToggleTheatre, TurnGround, TurnLetters,
};
use crate::habits;

/// How much a key changes the loudness, in hundredths.
const LOUDER: i8 = 5;

impl PlayerView {
    pub(super) fn with_commands<E: InteractiveElement>(view: E, cx: &mut Context<Self>) -> E {
        /// Commands that need neither the window nor what is in the command.
        macro_rules! hear {
            ($view:expr, $($action:ident => $run:expr;)*) => {
                $view$(.on_action(cx.listener(|view, _: &$action, _, cx| {
                    let run: fn(&mut Self, &mut Context<Self>) = $run;
                    run(view, cx);
                })))*
            };
        }
        let view = hear!(view,
            TogglePlay => Self::toggle_play;
            LongBack => |view, cx| view.jump(-10, cx);
            LongOn => |view, cx| view.jump(10, cx);
            ShortBack => |view, cx| view.jump(-5, cx);
            ShortOn => |view, cx| view.jump(5, cx);
            Louder => |view, cx| view.turn_volume(|it| it.changed(LOUDER), cx);
            Quieter => |view, cx| view.turn_volume(|it| it.changed(-LOUDER), cx);
            ToggleSound => |view, cx| view.turn_volume(Volume::toggled, cx);
            GoToBeginning => |view, cx| view.go_to_part(0.0, cx);
            GoToEnd => |view, cx| view.go_to_part(1.0, cx);
            PreviousPicture => |view, cx| view.go(cx, onyx_player::Player::step_back);
            NextPicture => |view, cx| view.go(cx, onyx_player::Player::step_on);
            Slower => |view, cx| view.change_speed(Speed::slower, cx);
            Faster => |view, cx| view.change_speed(Speed::faster, cx);
            PreviousChapter => |view, cx| view.go(cx, |player| player.seek_chapter(false));
            NextChapter => |view, cx| view.go(cx, |player| player.seek_chapter(true));
            PreviousFile => |view, cx| view.step(Way::Back, cx);
            NextFile => |view, cx| view.step(Way::On, cx);
            ToggleRepeat => |view, cx| view.turn_end(AtEnd::Repeat, cx);
            ToggleEven => Self::toggle_even;
            ToggleStats => Self::toggle_stats;
            ToggleNext => |view, cx| view.turn_end(AtEnd::Next, cx);
            ToggleSubtitles => Self::toggle_words;
            LargerSubtitles => |view, cx| view.turn_words(Habits::grow_words, size_sign, cx);
            SmallerSubtitles => |view, cx| view.turn_words(Habits::shrink_words, size_sign, cx);
            TurnLetters => |view, cx| {
                view.turn_words(Habits::turn_letters, |it| Sign::Letters(it.letters.get()), cx);
            };
            TurnGround => |view, cx| {
                view.turn_words(Habits::turn_ground, |it| Sign::Ground(it.ground.get()), cx);
            };
            ToggleTheatre => |view, cx| view.toggle_extent(Extent::Theatre, cx);
            ToggleFullScreen => Self::toggle_full_screen;
            ToggleSmall => |view, cx| view.toggle_extent(Extent::Small, cx);
        );
        view.on_action(cx.listener(Self::press_space))
            .on_key_up(cx.listener(Self::key_up))
            .on_action(cx.listener(|view, _: &LeaveLarge, _: &mut Window, cx| {
                match view.extent {
                    // Closes the card, for example.
                    Extent::Inside => cx.propagate(),
                    Extent::Small => cx.emit(PlayerEvent::KeysLeft),
                    Extent::Theatre | Extent::Full => {
                        cx.emit(PlayerEvent::ExtentWanted(Extent::Inside));
                    }
                }
            }))
            .on_action(cx.listener(|view, GoToTenth(tenth), _, cx| {
                view.go_to_part(f64::from(*tenth) / 10.0, cx);
            }))
            .on_action(cx.listener(|view, ChooseSpeed(at), _, cx| {
                let speed = Speed::all().nth(*at);
                view.change_speed(|before| speed.unwrap_or(before), cx);
            }))
            .on_action(cx.listener(|view, ChooseTrack(track), _, cx| {
                view.act(cx, |player| player.set_track(*track));
            }))
            .on_action(cx.listener(|view, ChooseSubtitles(at), _, cx| {
                view.choose_words(*at, cx);
            }))
    }

    /// Goes somewhere, and shows where that is.
    pub(super) fn go(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut onyx_player::Player<std::sync::Arc<gpui_kit::RenderImage>>),
    ) {
        self.act(cx, change);
        self.show_controls(cx);
    }

    fn jump(&mut self, seconds: i32, cx: &mut Context<Self>) {
        self.go(cx, |player| player.seek_by(seconds.into()));
        self.show_sign(Sign::Jump(seconds), cx);
    }

    pub(super) fn go_to_part(&mut self, part: f64, cx: &mut Context<Self>) {
        self.go(cx, |player| player.seek_to_part(part));
    }

    /// Changes the loudness, also for the next film.
    pub(super) fn turn_volume(
        &mut self,
        turn: impl FnOnce(Volume) -> Volume,
        cx: &mut Context<Self>,
    ) {
        let volume = turn(habits::now(cx).volume);
        self.set_volume(volume, cx);
        self.show_sign(
            if volume.is_silent() {
                Sign::Silent
            } else {
                Sign::Volume(volume.hundredths())
            },
            cx,
        );
    }

    pub(super) fn set_volume(&mut self, volume: Volume, cx: &mut Context<Self>) {
        habits::change(cx, |habits| habits.volume = volume);
        self.act(cx, |player| player.set_volume(volume));
    }

    fn toggle_even(&mut self, cx: &mut Context<Self>) {
        let loudness = habits::now(cx).loudness.toggled();
        habits::change(cx, |habits| habits.loudness = loudness);
        self.act(cx, |player| player.set_loudness(loudness));
        self.show_sign(Sign::Loudness(loudness), cx);
    }

    fn change_speed(&mut self, change: impl FnOnce(Speed) -> Speed, cx: &mut Context<Self>) {
        let Some(speed) = self.player().map(|player| change(player.look().speed)) else {
            return;
        };
        self.set_speed(speed, cx);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "there are eight speeds, each of whole quarters"
        )]
        self.show_sign(Sign::Speed((speed.factor() * 4.0) as u8), cx);
    }

    /// Changes how subtitles look, also in the next film.
    fn turn_words(
        &mut self,
        turn: impl FnOnce(&mut Habits),
        sign: impl FnOnce(&Habits) -> Sign,
        cx: &mut Context<Self>,
    ) {
        habits::change(cx, turn);
        self.show_sign(sign(&habits::now(cx)), cx);
    }

    pub(super) fn toggle_full_screen(&mut self, cx: &mut Context<Self>) {
        self.toggle_extent(Extent::Full, cx);
    }

    pub(super) fn toggle_extent(&mut self, extent: Extent, cx: &mut Context<Self>) {
        let wanted = if self.extent == extent {
            Extent::Inside
        } else {
            extent
        };
        cx.emit(PlayerEvent::ExtentWanted(wanted));
    }
}

fn size_sign(habits: &Habits) -> Sign {
    Sign::WordsSize(habits.words_size.get())
}
