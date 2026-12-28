//! What runs in terminals, and how they look.

use gpui_kit::App;
use onyx_terminal::{CursorShape, OpenHere};

use super::Section;
use crate::settings::SettingsView;
use crate::settings::choices::{Choices, Shared, at, number_at};
use crate::settings::inputs::field;

pub(super) fn sections(view: &SettingsView, cx: &App) -> Vec<Section> {
    let all = Choices::<onyx_terminal::Settings, _>::of(Shared, cx);
    let cursors = [
        (CursorShape::Block, "Block"),
        (CursorShape::Beam, "Beam"),
        (CursorShape::Underline, "Underline"),
    ];
    let places = [
        (OpenHere::Tab, "Tab in Onyx"),
        (OpenHere::Other, "Terminal app"),
    ];
    let (shell, other) = (view.inputs.shell.clone(), view.inputs.terminal.clone());
    let programs = vec![
        all.custom("Shell", at!(shell), move |_, _| field(&shell, "Shell"))
            .about(
                "What runs in new tabs, with its arguments. Empty for the shell of your account.",
            )
            .words("bash zsh fish command program"),
        all.one_of("“Open a terminal here” opens", places, at!(open_here))
            .about("In menus and with its key.")
            .words("external system"),
        all.custom("Terminal app", at!(other_terminal), move |_, _| {
            field(&other, "Terminal app")
        })
        .about("With its arguments. Empty for that of the system.")
        .words("other external program"),
    ];
    vec![
        Section::new("Programs", programs),
        Section::new(
            "Window",
            vec![
                all.steps(
                    "Lines to look back at",
                    vec![0, 1_000, 5_000, 10_000, 20_000, 50_000, 100_000, 200_000],
                    |lines: u32| lines.to_string(),
                    number_at!(history),
                )
                .about("For new terminals. More lines need more memory.")
                .words("history scrollback"),
                all.one_of("Cursor", cursors, at!(cursor))
                    .words("caret shape"),
                all.switch("Blinking cursor", at!(blinks)),
                all.switch("Copy text as soon as it is chosen", at!(copies_chosen))
                    .words("select clipboard"),
            ],
        ),
    ]
}
