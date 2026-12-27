//! "Stats for nerds": what is in the film, and what it costs to show it (PLY-10).

use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, MouseButton, Pixels, Role, Task, black, div, px, white};
use onyx_player::{Film, Size};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::figures;
use onyx_ui::tokens::{space, text};

use super::controls::light;
use super::{Extent, PlayerView};
use crate::actions::ToggleStats;

/// Numbers that change faster cannot be read.
const PAUSE: Duration = Duration::from_millis(500);

/// Below the title.
const TOP: Pixels = px(48.0);

/// The place for what the numbers are.
const LABELS: Pixels = px(96.0);

/// In smaller players it would cover the film.
const LEAST: Pixels = px(280.0);

/// A name, and what there is to say about it.
type Line = (&'static str, String);

pub(super) struct Panel {
    lines: Vec<Line>,
    /// When was counted last, and how many pictures there had been.
    counted: (Instant, u64),
    _counting: Task<()>,
}

#[cfg(test)]
impl Panel {
    pub(super) fn lines(&self) -> &[Line] {
        &self.lines
    }
}

impl PlayerView {
    pub(super) fn toggle_stats(&mut self, cx: &mut Context<Self>) {
        self.stats = if self.stats.is_some() {
            None
        } else {
            let shown = self.player().map_or(0, |player| player.stats().shown);
            Some(Panel {
                lines: self.stat_lines(None),
                counted: (Instant::now(), shown),
                _counting: Self::count(cx),
            })
        };
        cx.notify();
    }

    fn count(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor().timer(PAUSE).await;
                // Fails when the view is gone.
                if view.update(cx, Self::count_again).is_err() {
                    return;
                }
            }
        })
    }

    fn count_again(&mut self, cx: &mut Context<Self>) {
        let shown = self.player().map_or(0, |player| player.stats().shown);
        let Some(panel) = &mut self.stats else {
            return;
        };
        let (last, before) = panel.counted;
        panel.counted = (Instant::now(), shown);
        // The next film begins at nothing.
        let more = u32::try_from(shown.saturating_sub(before)).unwrap_or(u32::MAX);
        let speed = f64::from(more) / last.elapsed().as_secs_f64().max(1e-3);
        let lines = self.stat_lines(Some(speed));
        if let Some(panel) = &mut self.stats
            && panel.lines != lines
        {
            panel.lines = lines;
            cx.notify();
        }
    }

    /// `speed` is how many pictures were shown in a second, once that is known.
    fn stat_lines(&self, speed: Option<f64>) -> Vec<Line> {
        let Some(player) = self.player() else {
            return Vec::new();
        };
        let (film, stats) = (player.film(), player.stats());
        let mut lines = film_lines(film, player.look().size);
        if let Some(sound) = film.sounds.get(player.track()) {
            lines.push(("Sound", sound.codec.clone()));
        }
        if film.vision.is_some() {
            let speed = speed.map_or_else(|| "…".into(), |speed| format!("{speed:.0}"));
            lines.push(("Shown", format!("{speed} pictures a second")));
            let all = stats.shown + stats.dropped;
            lines.push(("Left out", format!("{} of {all}", stats.dropped)));
            lines.push(("Ready", format!("{} pictures", player.ready())));
            let behind = if film.sounds.is_empty() {
                "the clock"
            } else {
                "the sound"
            };
            let late = stats.late.as_millis();
            lines.push(("Picture", format!("{late} ms behind {behind}")));
        }
        lines.push(("Waited", times(stats.stalls)));
        lines
    }

    pub(super) fn stats_panel(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let panel = self.stats.as_ref()?;
        if self.extent == Extent::Small || self.room.size.width < LEAST {
            return None;
        }
        let top = if self.has_title() { TOP } else { space::SMALL };
        let line = |(name, words): &Line| {
            div()
                .flex()
                .child(
                    div()
                        .w(LABELS)
                        .flex_none()
                        .text_color(white().opacity(0.7))
                        .child(*name),
                )
                .child(words.clone())
        };
        let close = icon_button("close-stats", IconName::X, Room::Row)
            .custom(light(cx))
            .accessibility_label("Close the stats")
            .tooltip("Close the stats")
            .on_click(cx.listener(|view, _, window, cx| {
                view.focus(window, cx);
                window.dispatch_action(Box::new(ToggleStats), cx);
            }));
        let told: Vec<_> = panel
            .lines
            .iter()
            .map(|(name, it)| format!("{name}: {it}"))
            .collect();
        let panel = div()
            .id("stats")
            .role(Role::Group)
            .aria_label("Stats for nerds")
            .aria_description(told.join(", "))
            .test_support()
            .absolute()
            .top(top)
            .left(space::MEDIUM)
            // A click on it is none on the film.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .items_start()
            .gap(space::SMALL)
            .pl(px(12.0))
            .pr(px(6.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .bg(black().opacity(0.7))
            .text_size(text::SMALL)
            .font_features(figures())
            .child(div().py(px(2.0)).children(panel.lines.iter().map(line)))
            .child(close);
        Some(panel)
    }
}

fn film_lines(film: &Film, shown: Size) -> Vec<Line> {
    let Some(vision) = &film.vision else {
        return Vec::new();
    };
    let light = if vision.is_bright() { ", HDR" } else { "" };
    let rate = vision.rate.per_second();
    // 30, but 29.97.
    let rate = format!("{rate:.2}");
    let rate = rate.trim_end_matches('0').trim_end_matches('.');
    vec![
        (
            "Film",
            format!("{}{light}, {rate} pictures a second", vision.codec),
        ),
        ("Size", sides(vision.size)),
        ("Drawn as", sides(shown)),
    ]
}

fn sides(size: Size) -> String {
    format!("{} × {}", size.width(), size.height())
}

fn times(count: u64) -> String {
    match count {
        0 => "never".into(),
        1 => "once".into(),
        more => format!("{more} times"),
    }
}
