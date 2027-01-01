//! Light and dark, the layout of the window, letters, rows and movement. The themes follow below as cards.

use gpui_kit::component::select::Select;
use gpui_kit::prelude::*;
use gpui_kit::{App, Entity};
use onyx_appearance::{Brightness, Settings as Looks};
use onyx_appearance_ui::AppearanceModel;
use onyx_settings::{General, Motion};
use onyx_theme::{Density, Panes};
use onyx_ui::components::Segments;

use super::Section;
use crate::settings::SettingsView;
use crate::settings::accent::swatches;
use crate::settings::choices::{Choices, Field, Shared, at, number_at};
use crate::settings::setting::Setting;

pub(super) fn sections(view: &SettingsView, cx: &App) -> Vec<Section> {
    let all = Choices::of(view.appearance.clone(), cx);
    let general = Choices::<General, _>::of(Shared, cx);

    let model = view.appearance.read(cx);
    let has_both = model.settings().theme.has_both();
    let brightness = [
        (Brightness::System, "As the system"),
        (Brightness::Light, "Light"),
        (Brightness::Dark, "Dark"),
    ];
    let mut looks = all
        .one_of("Light or dark", brightness, at!(brightness))
        .words("mode night day bright");
    if !has_both {
        looks = looks.about("The chosen theme is only one of them. Most of those below are both.");
    }
    let hex = view.inputs.accent.clone();
    let accent = all
        .custom("Accent colour", at!(accent), move |now, choose| {
            swatches(now, &choose, &hex)
        })
        .about("For buttons and marks. It is changed a little where it could not be read.")
        .words("color highlight");

    let options = Density::ALL.map(|density| (density, density.title()));
    let rows = Field {
        get: |looks: &Looks| looks.density,
        set: |looks, density| looks.density = density,
    };
    let rows = all.custom("Height of rows", rows, move |now, choose| {
        Segments::new("Height of rows", now, options, move |value, window, cx| {
            choose(value, window, cx);
        })
    });
    let motions = [
        (Motion::System, "As the system"),
        (Motion::On, "On"),
        (Motion::Off, "Off"),
    ];
    let layouts = Panes::ALL.map(|panes| (panes, panes.title()));
    let layout = all
        .one_of("Layout of the window", layouts, at!(panes))
        .about("Edge to edge leaves out the gaps and the round corners.")
        .words("panes flat plain page container border padding margin radius corners");
    vec![
        Section::new("Colours", vec![looks, accent]),
        Section::new("Window", vec![layout]),
        Section::new("Letters", letters(view, &all)),
        Section::new(
            "Rows and movement",
            vec![
                rows.words("density compact comfortable list spacing"),
                general
                    .one_of("Animations", motions, at!(motion))
                    .words("motion reduce slide fade"),
                general
                    .switch("Smooth scrolling", at!(smooth_wheel))
                    .words("mouse wheel"),
            ],
        ),
    ]
}

fn letters(view: &SettingsView, all: &Choices<Looks, Entity<AppearanceModel>>) -> Vec<Setting> {
    let pixels = |size: u32| format!("{size} px");
    let (interface, code) = (view.fonts.interface.clone(), view.fonts.code.clone());
    let font = |title: &'static str, select: Entity<_>| {
        move |_: Option<String>, _| {
            Select::new(&select)
                .w(gpui_kit::px(220.0))
                .accessibility_label(title)
        }
    };
    vec![
        all.custom("Font", at!(fonts.interface), font("Font", interface))
            .words("letters typeface family interface"),
        all.steps(
            "Font size",
            (12..=20).collect(),
            pixels,
            number_at!(fonts.interface_size),
        )
        .words("letters text larger smaller zoom"),
        all.custom(
            "Font for code",
            at!(fonts.code),
            font("Font for code", code),
        )
        .about("In the editor, in changes and in terminals.")
        .words("letters typeface family monospace"),
        all.steps(
            "Font size for code",
            (9..=24).collect(),
            pixels,
            number_at!(fonts.code_size),
        )
        .words("letters text larger smaller zoom monospace"),
    ]
}
