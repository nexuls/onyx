//! The page with kind, size, dates and place.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, ClipboardItem, Context, Div, SharedString, div, px};
use jiff::ZonedDateTime;
use onyx_properties::{Facts, Shared};
use onyx_ui::components::{Room, icon_button, word_button};
use onyx_ui::tokens::{Palette, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, moment_in_full};

use super::{PropertiesEvent, PropertiesView};
use crate::words;

/// A button that puts a text on the clipboard.
pub(super) fn copy_button(label: SharedString, text: SharedString) -> Button {
    icon_button(label.clone(), IconName::Copy, Room::Row)
        .accessibility_label(label.clone())
        .tooltip(label)
        .on_click(move |_, _, cx: &mut App| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        })
}

/// One line: what it is about, and what is known.
pub(super) fn line(label: &'static str, palette: &Palette) -> Div {
    let label = div()
        .flex_none()
        .w(px(112.0))
        .text_color(palette.muted.hsla())
        .child(label);
    div()
        .min_h(px(28.0))
        .py(space::TIGHT)
        .flex()
        .items_start()
        .gap(space::SMALL)
        .text_sm()
        .child(label)
}

fn value(text: impl Into<SharedString>) -> Div {
    div().flex_1().min_w_0().child(text.into())
}

fn quiet(text: String, palette: &Palette) -> Div {
    let text = div().child(text);
    text.text_size(text::SMALL).text_color(palette.muted.hsla())
}

impl PropertiesView {
    pub(super) fn general(&self, facts: &Facts, cx: &Context<Self>) -> Div {
        let palette = cx.strata().palette();
        let line = |label| line(label, &palette);
        let single = facts.single();
        let kind = facts.kind.as_ref();
        let title = kind.and_then(|kind| kind.title.clone());
        // How many there are of each kind is said above.
        let kind_line = (single.is_some() || title.is_some()).then(|| {
            let words = match &title {
                Some(title) => title.clone(),
                None => words::kind(facts),
            };
            // For whoever has to tell it to a program.
            let name = kind.filter(|_| title.is_some());
            let name = name.map(|kind| quiet(kind.name.clone(), &palette));
            line("Type").child(value(words).children(name))
        });
        let page = div().flex().flex_col();
        let page = page
            .children(kind_line)
            .children(self.sizes(facts, &palette, cx))
            .children(match facts.folder() {
                Shared::Same(folder) => {
                    let path = single.map_or(folder.as_path(), |item| item.path.as_path());
                    let copy = SharedString::from(path.to_string_lossy().into_owned());
                    let shown = folder.as_path().display().to_string();
                    Some(
                        line("Folder")
                            .child(value(shown))
                            .child(copy_button("Copy the whole path".into(), copy)),
                    )
                }
                Shared::Mixed => Some(line("Folder").child(value("Different folders"))),
                // The root of a drive is in none.
                Shared::Nothing => None,
            })
            .children(
                single
                    .and_then(|item| item.target.as_ref())
                    .map(|target| line("Leads to").child(value(target.display().to_string()))),
            )
            .children(Self::usual_app(facts, &palette, cx));

        let now = ZonedDateTime::now();
        let modified = Shared::of(facts.items().iter().map(|item| item.entry.modified));
        let dates = [
            ("Modified", modified),
            (
                "Created",
                Shared::of([single.and_then(|item| item.created)]),
            ),
            (
                "Last opened",
                Shared::of([single.and_then(|item| item.accessed)]),
            ),
        ];
        page.children(dates.into_iter().filter_map(|(label, date)| {
            let words = match date {
                Shared::Same(date) => moment_in_full(date, &now),
                Shared::Mixed => "Different dates".into(),
                Shared::Nothing => return None,
            };
            // Broken clocks and disks can hold dates that no calendar reaches.
            (!words.is_empty()).then(|| line(label).child(value(words)))
        }))
        .when(facts.missing > 0, |page| {
            let words = format!("{} of the chosen files could not be read.", facts.missing);
            page.child(quiet(words, &palette).mt(space::SMALL))
        })
    }

    fn sizes(&self, facts: &Facts, palette: &Palette, cx: &App) -> Vec<Div> {
        let line = |label| line(label, palette);
        if let Some(size) = facts.size() {
            let has_content = facts.kinds().files > 0;
            let on_disk = facts.single().and_then(|item| item.on_disk);
            let lines = [
                Some(line("Size").child(value(words::size(size)))),
                on_disk.map(|size| line("On the drive").child(value(size.to_string()))),
            ];
            return lines
                .into_iter()
                .flatten()
                .filter(|_| has_content)
                .collect();
        }
        let Some(size) = &self.size else {
            return Vec::new();
        };
        let size = size.read(cx);
        let sum = &size.measured;
        let words = if size.done {
            words::size(sum.size)
        } else {
            format!("{} so far…", sum.size)
        };
        let on_disk = sum.on_disk.filter(|_| size.done);
        let left_out = words::left_out(sum).filter(|_| size.done);
        let sizes = value(words).children(left_out.map(|words| quiet(words, palette)));
        [
            Some(line("Size").child(sizes)),
            on_disk.map(|size| line("On the drive").child(value(size.to_string()))),
            Some(line("Contents").child(value(words::contents(sum)))),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Which app opens files like these, and the way to another one.
    fn usual_app(facts: &Facts, palette: &Palette, cx: &Context<Self>) -> Option<Div> {
        if !facts.has_choices {
            return None;
        }
        let title = match &facts.usual {
            Some(app) => app.title.clone(),
            None => "Not chosen yet".into(),
        };
        let change: AnyElement = word_button("change-app", "Change…", Room::Row)
            .tooltip("Choose the usual app for files of this type")
            .on_click(cx.listener(|view, _, _, cx| {
                if let Some(facts) = view.facts() {
                    cx.emit(PropertiesEvent::AppWanted(facts.paths()));
                }
            }))
            .into_any_element();
        Some(
            line("Opens with", palette)
                .child(value(title))
                .child(change),
        )
    }
}
