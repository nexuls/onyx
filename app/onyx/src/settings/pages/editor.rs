//! How texts are shown and saved.

use gpui_kit::App;
use onyx_editor::{Autosave, Indent, Settings};

use super::Section;
use crate::settings::choices::{Choices, Shared, at};

pub(super) fn sections(cx: &App) -> Vec<Section> {
    let all = Choices::<Settings, _>::of(Shared, cx);
    let indents = [
        (Indent::Spaces(2), "2 spaces"),
        (Indent::Spaces(4), "4 spaces"),
        (Indent::Spaces(8), "8 spaces"),
        (Indent::Tab, "Tab"),
    ];
    let autosaves = [
        (Autosave::Off, "Off"),
        (Autosave::AfterPause, "After a pause"),
        (Autosave::OnLeaving, "When leaving"),
    ];
    vec![
        Section::new(
            "Text",
            vec![
                all.switch("Wrap long lines", at!(wraps))
                    .words("word break"),
                all.switch("Line numbers", at!(line_numbers))
                    .words("gutter"),
                all.switch("Colours for code", at!(colors))
                    .words("syntax highlighting colors"),
                all.one_of("Indent new files with", indents, at!(indent))
                    .about("Files with lines that are indented keep their way.")
                    .words("indentation tabs"),
            ],
        ),
        Section::new(
            "Saving",
            vec![
                all.one_of("Save by itself", autosaves, at!(autosave))
                    .words("autosave automatic"),
                all.switch("Remove spaces at the ends of lines", at!(trims))
                    .words("trim trailing whitespace"),
                all.switch("End the last line with a break", at!(ends_last_line))
                    .words("final newline"),
            ],
        ),
    ]
}
