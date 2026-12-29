//! Signals (TLK-08): the banner that the speaker and all guests see, and the buttons that a
//! guest presses for it.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, FontWeight, Role, SharedString, Subscription, Window, div, px,
};
use onyx_guests::Host;
use onyx_guests::talk::{Hue, Sent, Signal, Symbol, TalkState};
use onyx_theme::Vein;
use onyx_ui::components::{Available as _, Room, word_button};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::{Sharing, Visiting};

/// More would cover the slide.
const MOST: usize = 3;

/// How a symbol looks.
#[must_use]
pub const fn signal_icon(symbol: Symbol) -> IconName {
    match symbol {
        Symbol::Clock => IconName::Clock,
        Symbol::Loud => IconName::Volume2,
        Symbol::Question => IconName::CircleQuestionMark,
        Symbol::Hand => IconName::Hand,
        Symbol::Pause => IconName::Pause,
        Symbol::Slow => IconName::Turtle,
        Symbol::Good => IconName::ThumbsUp,
        Symbol::Bell => IconName::Bell,
    }
}

/// The colour of the theme that stands for this one.
#[must_use]
pub const fn signal_vein(hue: Hue) -> Vein {
    match hue {
        Hue::Yellow => Vein::Amber,
        Hue::Red => Vein::Coral,
        Hue::Green => Vein::Jade,
        Hue::Blue => Vein::Azure,
        Hue::Violet => Vein::Orchid,
    }
}

/// Finds what guests tell now.
type Look = dyn Fn(&App) -> Vec<Sent>;

/// What guests tell now, large enough to be seen from the corner of an eye. It belongs over
/// the slide in the speaker view, and never before the audience. Empty most of the time.
pub struct SignalBanner {
    sent: Box<Look>,
    _changed: Subscription,
}

impl SignalBanner {
    /// For the speaker.
    pub fn of_talk(sharing: Entity<Sharing>, cx: &mut Context<Self>) -> Self {
        Self {
            _changed: cx.observe(&sharing, |_, _, cx| cx.notify()),
            sent: Box::new(move |cx| {
                let sent = sharing.read(cx).host().map(Host::sent);
                sent.into_iter().flatten().cloned().collect()
            }),
        }
    }

    /// For a guest.
    pub fn of_visit(visiting: Entity<Visiting>, cx: &mut Context<Self>) -> Self {
        Self {
            _changed: cx.observe(&visiting, |_, _, cx| cx.notify()),
            sent: Box::new(move |cx| {
                // Without a connection nobody would say when it is over.
                let seat = visiting.read(cx).seat().filter(|(_, is_in)| *is_in);
                let state = seat.and_then(|(seat, _)| seat.state());
                state.map_or_else(Vec::new, |state| state.sent().to_vec())
            }),
        }
    }
}

impl Render for SignalBanner {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sent = (self.sent)(cx);
        let newest = sent.iter().rev().take(MOST).enumerate();
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(space::SMALL)
            .children(newest.map(|(place, sent)| banner(place, sent, cx)))
    }
}

fn banner(place: usize, Sent { who, signal }: &Sent, cx: &App) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let back = palette.vein(signal_vein(signal.hue));
    let ink = palette.ink_on(back).hsla();
    let icon = Icon::new(signal_icon(signal.symbol)).with_size(px(30.0));
    let words = div()
        .text_size(px(26.0))
        .line_height(px(32.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(SharedString::from(signal.words.to_string()));
    div()
        .id(("signal", place))
        .role(Role::Status)
        .aria_label(SharedString::from(format!("{who}: {}", signal.words)))
        .test_support()
        .max_w_full()
        .flex()
        .items_center()
        .gap(space::MEDIUM)
        .px(px(20.0))
        .py(px(12.0))
        .rounded(radius::CARD)
        .shadow_lg()
        .bg(back.hsla())
        .text_color(ink)
        .child(icon.flex_none().text_color(ink))
        .child(
            div()
                .min_w_0()
                .child(words)
                .child(div().text_sm().child(SharedString::from(who.to_string()))),
        )
}

/// What this guest can tell. Nothing if the speaker has no buttons.
pub(crate) fn signal_buttons(
    visiting: &Entity<Visiting>,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let it = visiting.read(cx);
    let signals = it.state().map(TalkState::signals)?;
    if signals.is_empty() {
        return None;
    }
    let is_ready = it.can_signal(cx.background_executor().now());
    let palette = cx.strata().palette();
    let button = |(place, Signal { words, symbol, hue }): (usize, &Signal)| {
        let color = palette.ink(signal_vein(*hue)).hsla();
        let icon = Icon::new(signal_icon(*symbol)).text_color(color);
        let (words, visiting) = (words.clone(), visiting.clone());
        word_button(("send-signal", place), words.to_string(), Room::Bar)
            .icon(icon)
            .available(is_ready)
            .on_click(move |_, _, cx| {
                visiting.update(cx, |it, cx| it.signal(words.clone(), cx));
            })
    };
    let row = div()
        .id("signals")
        .role(Role::Toolbar)
        .aria_label("Signals to the speaker")
        .test_support()
        .flex()
        .flex_wrap()
        .gap(space::TIGHT)
        .children(signals.iter().enumerate().map(button));
    Some(row)
}
