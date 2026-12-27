//! What a key did, shown in the middle for a moment, as nobody looks at the bar then.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::motion::transition;
use gpui_kit::component::Icon;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Role, SharedString, Task, Window, black, div, px, white};
use onyx_player::Loudness;
use onyx_player::now_playing::AtEnd;
use onyx_ui::tokens::{motion, space};

use super::PlayerView;

/// So long it stays, and jumps that follow within this time are added up.
const STAYS: Duration = Duration::from_millis(700);

/// What is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sign {
    Play,
    Pause,
    /// Seconds, less than nothing for back.
    Jump(i32),
    /// Hundredths.
    Volume(u8),
    Silent,
    /// Quarters of the normal speed.
    Speed(u8),
    WordsOn,
    WordsOff,
    /// The film has no subtitles.
    NoWords,
    /// Hundredths of the usual size.
    WordsSize(u16),
    /// Hundredths.
    Letters(u8),
    Ground(u8),
    AtEnd(AtEnd),
    Loudness(Loudness),
}

pub(super) struct Shown {
    pub(super) sign: Sign,
    /// Still there, but on its way out.
    is_leaving: bool,
    _leaving: Task<()>,
}

impl Sign {
    const fn icon(self) -> IconName {
        match self {
            Self::Play => IconName::Play,
            Self::Pause => IconName::Pause,
            Self::Jump(seconds) if seconds < 0 => IconName::Rewind,
            Self::Jump(_) => IconName::FastForward,
            Self::Volume(..50) => IconName::Volume1,
            Self::Volume(_) => IconName::Volume2,
            Self::Silent => IconName::VolumeX,
            Self::Speed(_) => IconName::Gauge,
            Self::WordsOff | Self::NoWords => IconName::CaptionsOff,
            Self::WordsOn | Self::WordsSize(_) | Self::Letters(_) | Self::Ground(_) => {
                IconName::Captions
            }
            Self::Loudness(_) => IconName::AudioLines,
            Self::AtEnd(AtEnd::Stop) => IconName::CircleStop,
            Self::AtEnd(AtEnd::Repeat) => IconName::Repeat,
            Self::AtEnd(AtEnd::Next) => IconName::ListVideo,
        }
    }

    /// For people who cannot see the icon, and beside it where a number says more.
    fn words(self) -> SharedString {
        match self {
            Self::Play => "Play".into(),
            Self::Pause => "Pause".into(),
            Self::Jump(seconds) => format!("{} seconds", seconds.abs()).into(),
            Self::Volume(hundredths) => format!("{hundredths} %").into(),
            Self::Silent => "Sound off".into(),
            Self::WordsOn => "Subtitles on".into(),
            Self::WordsOff => "Subtitles off".into(),
            Self::NoWords => "No subtitles".into(),
            Self::WordsSize(hundredths) => format!("Size {hundredths} %").into(),
            Self::Letters(hundredths) => format!("Letters {hundredths} %").into(),
            Self::Ground(hundredths) => format!("Ground {hundredths} %").into(),
            Self::Loudness(Loudness::Even) => "Even volume".into(),
            Self::Loudness(Loudness::AsMade) => "Volume as it was made".into(),
            Self::AtEnd(AtEnd::Stop) => "Stops at the end".into(),
            Self::AtEnd(AtEnd::Repeat) => "Repeats".into(),
            Self::AtEnd(AtEnd::Next) => "Goes on with the next file".into(),
            Self::Speed(quarters) => speed_words(f64::from(quarters) / 4.0),
        }
    }

    const fn is_icon_enough(self) -> bool {
        matches!(self, Self::Play | Self::Pause | Self::Silent)
    }
}

/// As on `YouTube`: `1.5×`.
pub(super) fn speed_words(factor: f64) -> SharedString {
    format!("{factor}×").into()
}

impl PlayerView {
    pub(super) fn show_sign(&mut self, sign: Sign, cx: &mut Context<Self>) {
        let sign = match (sign, self.sign.as_ref().map(|shown| shown.sign)) {
            (Sign::Jump(more), Some(Sign::Jump(before))) if more.signum() == before.signum() => {
                Sign::Jump(before.saturating_add(more))
            }
            (sign, _) => sign,
        };
        let leaving = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(STAYS).await;
            let _ = view.update(cx, |view, cx| {
                if let Some(shown) = &mut view.sign {
                    shown.is_leaving = true;
                }
                cx.notify();
            });
            // Until it has faded out.
            cx.background_executor().timer(STAYS).await;
            let _ = view.update(cx, |view, _| view.sign = None);
        });
        self.sign = Some(Shown {
            sign,
            is_leaving: false,
            _leaving: leaving,
        });
        cx.notify();
    }

    pub(super) fn sign(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let shown = self.sign.as_ref();
        let target = if shown.is_some_and(|shown| !shown.is_leaving) {
            1.0
        } else {
            0.0
        };
        let there: f32 = transition("sign", target, motion::fast(), window, cx);
        let sign = shown?.sign;
        let words = sign.words();
        let bubble = div()
            .id("sign")
            .role(Role::Status)
            .aria_label(words.clone())
            .test_support()
            .flex()
            .items_center()
            .gap(space::SMALL)
            .px(px(18.0))
            .py(px(12.0))
            .rounded_full()
            .bg(black().opacity(0.65))
            .text_color(white())
            .child(Icon::new(sign.icon()).size(px(24.0)))
            .when(!sign.is_icon_enough(), |it| it.child(words));
        let middle = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .opacity(there)
            .child(bubble);
        Some(middle.into_any_element())
    }
}
