//! Films and music.

use gpui_kit::App;
use onyx_player::{AtEnd, Habits, Loudness, Speed, Volume};
use onyx_player_ui::SeenFilms;

use super::Section;
use crate::settings::SettingsView;
use crate::settings::asking::button;
use crate::settings::choices::{Choices, Field, Shared, at, number_at};
use crate::settings::inputs::field;
use crate::settings::setting::Setting;

pub(super) fn sections(view: &SettingsView, cx: &App) -> Vec<Section> {
    let all = Choices::<Habits, _>::of(Shared, cx);
    let ends = [
        (AtEnd::Stop, "Stop"),
        (AtEnd::Repeat, "Repeat"),
        (AtEnd::Next, "Next file"),
    ];
    let volume = Field {
        get: |habits: &Habits| u32::from(habits.volume.hundredths()),
        set: |habits, part| {
            let part = u8::try_from(part).unwrap_or(100);
            habits.volume = Volume::new(part, false).unwrap_or_default();
        },
    };
    let even = Field {
        get: |habits: &Habits| habits.loudness == Loudness::Even,
        set: |habits, even| {
            habits.loudness = if even {
                Loudness::Even
            } else {
                Loudness::AsMade
            };
        },
    };
    let speed = Field {
        get: |habits: &Habits| habits.speed.factor(),
        set: |habits, factor| habits.speed = Speed::near(factor),
    };
    vec![
        Section::new(
            "Playing",
            vec![
                all.steps(
                    "Volume",
                    (0..=20).map(|step| step * 5).collect(),
                    percent,
                    volume,
                )
                .words("sound loud"),
                all.switch("Even loudness", even)
                    .about("Quiet and loud parts come closer together.")
                    .words("sound volume normalize"),
                all.steps(
                    "Speed",
                    Speed::all().map(Speed::factor).collect(),
                    |factor: f64| format!("{factor}×"),
                    speed,
                ),
                all.one_of("At the end", ends, at!(at_end))
                    .words("repeat loop"),
                all.switch("Go on where a film was left", at!(goes_on))
                    .words("resume continue position"),
                Setting::new("Places where films were left", || {
                    button("Forget them", |_, cx| cx.set_global(SeenFilms::default()))
                })
                .words("history clear resume"),
            ],
        ),
        subtitles(view, &all),
        Section::new(
            "Around it",
            vec![
                all.switch("Go on in a corner when the tab is left", at!(shrinks))
                    .about("Only films do that. The key I does it by hand.")
                    .words("small player mini picture"),
                all.switch(
                    "Show in the media controls of the desktop",
                    at!(tells_desktop),
                )
                .words("mpris media keys"),
            ],
        ),
    ]
}

fn percent(part: u32) -> String {
    format!("{part} %")
}

fn subtitles(view: &SettingsView, all: &Choices<Habits, Shared>) -> Section {
    let language = view.inputs.language.clone();
    Section::new(
        "Subtitles",
        vec![
            all.switch("Show subtitles", at!(has_words))
                .words("captions"),
            all.custom("Language", at!(language), move |_, _| {
                field(&language, "Language")
            })
            .about("As in the file, such as en or eng.")
            .words("subtitles"),
            all.steps(
                "Size of subtitles",
                (2..=12).map(|step| step * 25).collect(),
                percent,
                number_at!(words_size),
            ),
            all.steps(
                "Strength of the letters",
                (1..=4).map(|step| step * 25).collect(),
                percent,
                number_at!(letters),
            )
            .words("subtitles opacity"),
            all.steps(
                "Strength of the ground behind them",
                (0..=4).map(|step| step * 25).collect(),
                percent,
                number_at!(ground),
            )
            .words("subtitles opacity background"),
        ],
    )
}
