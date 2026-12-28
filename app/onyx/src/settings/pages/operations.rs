//! What is asked before files are changed, and what is said afterwards.

use gpui_kit::App;
use onyx_transfer::{Dragging, Settings, TakenNames};

use super::Section;
use crate::settings::choices::{Choices, Shared, at};

pub(super) fn sections(cx: &App) -> Vec<Section> {
    let all = Choices::<Settings, _>::of(Shared, cx);
    let dragging = [
        (Dragging::Move, "Moves"),
        (Dragging::Copy, "Copies"),
        (Dragging::Ask, "Asks"),
    ];
    let names = [
        (TakenNames::Ask, "Ask"),
        (TakenNames::KeepBoth, "Keep both"),
        (TakenNames::Skip, "Skip"),
    ];
    vec![
        Section::new(
            "Questions",
            vec![
                all.switch("Ask before moving to the trash", at!(asks_before_trash))
                    .about("Deleting for good always asks.")
                    .words("confirm delete"),
                all.one_of("Dragging within a drive", dragging, at!(dragging))
                    .about("To another drive it copies.")
                    .words("drop mouse"),
                all.one_of("When a name is taken", names, at!(taken_names))
                    .about("Replacing a file is never done without asking.")
                    .words("conflict duplicate overwrite"),
            ],
        ),
        Section::new(
            "Long jobs",
            vec![
                all.switch("Notify when one has ended", at!(tells_desktop))
                    .about("If Onyx is not in front, and it took more than ten seconds.")
                    .words("desktop notification copy"),
            ],
        ),
    ]
}
