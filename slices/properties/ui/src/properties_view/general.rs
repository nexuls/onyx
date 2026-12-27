//! The page with name, kind, size, dates and place.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, Div, FontWeight, Pixels, SharedString, div, img, px,
};
use jiff::ZonedDateTime;
use onyx_properties::{Facts, Shared};
use onyx_ui::components::{FileIcon, Room, icon_button, word_button};
use onyx_ui::tokens::{Palette, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _, moment_in_full};

use super::line::{LABELS, line, quiet, value};
use super::{Form, PropertiesEvent, PropertiesView};
use crate::words;

const ICON: Pixels = px(48.0);
const ICON_BESIDE: Pixels = px(32.0);
const APP_ICON: Pixels = px(16.0);

/// A button that puts a text on the clipboard.
pub(super) fn copy_button(label: SharedString, text: SharedString) -> Button {
    icon_button(label.clone(), IconName::Copy, Room::Row)
        .accessibility_label(label.clone())
        .tooltip(label)
        .on_click(move |_, _, cx: &mut App| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        })
}

impl PropertiesView {
    /// What it is about: the icon above the labels, and the name above the values.
    fn name(&self, facts: &Facts, palette: &Palette) -> Div {
        let (size, room) = match self.form {
            Form::Dialog => (ICON, LABELS),
            Form::Sidebar => (ICON_BESIDE, ICON_BESIDE),
        };
        let single = facts.single();
        let icon = match single {
            Some(item) => {
                let name = SharedString::from(item.entry.name.display().to_string());
                let icon = FileIcon::new(item.entry.category).named(name);
                icon.size(size).into_any_element()
            }
            None => Icon::new(IconName::Files)
                .with_size(size)
                .text_color(palette.muted.hsla())
                .into_any_element(),
        };
        let heading = div()
            .font_weight(FontWeight::SEMIBOLD)
            // A name may be as long as 255 letters, without a gap to break it.
            .line_clamp(4)
            .child(words::heading(facts));
        // The type of a single one has a line of its own.
        let kinds = single.is_none().then(|| {
            let kinds = div().text_sm().child(words::kind(facts));
            kinds.text_color(palette.muted.hsla())
        });
        div()
            .mb(space::SMALL)
            .pb(space::MEDIUM)
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .flex()
            .items_center()
            .gap(space::MEDIUM)
            .child(
                div()
                    .flex_none()
                    .w(room)
                    .flex()
                    .justify_center()
                    .child(icon),
            )
            .child(div().flex_1().min_w_0().child(heading).children(kinds))
    }

    pub(super) fn general(&self, facts: &Facts, cx: &Context<Self>) -> Div {
        let palette = cx.strata().palette();
        let line = |label| line(label, self.form, &palette);
        let single = facts.single();
        let kind = facts.kind.as_ref();
        let title = kind.and_then(|kind| kind.title.clone());
        // How many there are of each kind is said above.
        let kind_line = (single.is_some() || title.is_some()).then(|| {
            let words = match &title {
                Some(title) => title.clone(),
                None => words::kind(facts),
            };
            line("Type").child(value(words))
        });
        let page = div()
            .flex()
            .flex_col()
            .children(
                self.above
                    .clone()
                    .map(|above| div().pb(space::MEDIUM).child(above)),
            )
            .child(self.name(facts, &palette));
        let page = page
            .children(kind_line)
            .children(self.usual_app(facts, &palette, cx))
            .children(match facts.folder() {
                Shared::Same(folder) => {
                    let path = single.map_or(folder.as_path(), |item| item.path.as_path());
                    let copy = SharedString::from(path.to_string_lossy().into_owned());
                    let shown = folder.as_path().display().to_string();
                    Some(
                        line("Location")
                            .child(value(shown))
                            .child(copy_button("Copy the whole path".into(), copy)),
                    )
                }
                Shared::Mixed => Some(line("Location").child(value("Different folders"))),
                // The root of a drive is in none.
                Shared::Nothing => None,
            })
            .children(
                single
                    .and_then(|item| item.target.as_ref())
                    .map(|target| line("Leads to").child(value(target.display().to_string()))),
            )
            .children(self.sizes(facts, &palette, cx));

        let now = ZonedDateTime::now();
        let modified = Shared::of(facts.items().iter().map(|item| item.entry.modified));
        let dates = [
            (
                "Created",
                Shared::of([single.and_then(|item| item.created)]),
            ),
            ("Modified", modified),
            (
                "Accessed",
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

    fn sizes(&self, facts: &Facts, palette: &Palette, cx: &Context<Self>) -> Vec<Div> {
        let line = |label| line(label, self.form, palette);
        if let Some(size) = facts.size() {
            let has_content = facts.kinds().files > 0;
            let on_disk = facts.single().and_then(|item| item.on_disk);
            let lines = [
                Some(line("Size").child(value(words::size(size)))),
                on_disk.map(|size| line("Size on disk").child(value(size.to_string()))),
            ];
            return lines
                .into_iter()
                .flatten()
                .filter(|_| has_content)
                .collect();
        }
        let Some(size) = &self.size else {
            // Beside the files, one folder after the other comes by.
            let calculate = word_button("calculate", "Calculate", Room::Row)
                .tooltip("Add up everything in it")
                .on_click(cx.listener(|view, _, _, cx| view.measure(cx)));
            return vec![line("Size").items_center().child(calculate)];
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
            on_disk.map(|size| line("Size on disk").child(value(size.to_string()))),
            Some(line("Contents").child(value(words::contents(sum)))),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Which app opens files like these, and the way to another one.
    fn usual_app(&self, facts: &Facts, palette: &Palette, cx: &Context<Self>) -> Option<Div> {
        if !facts.has_choices {
            return None;
        }
        let icon = facts.usual.as_ref().and_then(|app| app.icon.clone());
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
            line("Open with", self.form, palette)
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(space::SMALL)
                        .children(icon.map(|icon| img(icon).size(APP_ICON).flex_none()))
                        .child(value(title).truncate()),
                )
                .child(change),
        )
    }
}
