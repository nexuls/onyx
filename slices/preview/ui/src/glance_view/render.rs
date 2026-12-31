//! Draws the preview in all the room there is. Only what is in a folder takes no more than
//! it needs, since something else follows below it.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, Context, Div, Pixels, RenderImage, Role, ScrollHandle, SharedString,
    Window, canvas, div, img, px,
};
use onyx_core::Category;
use onyx_preview::Summary;
use onyx_ui::components::{FileIcon, Room, word_button};
use onyx_ui::tokens::{RowSizes as _, radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{GlanceView, Shown};

const ICON: Pixels = px(72.0);
/// These have more to look at.
const OWN_ICON: Pixels = px(128.0);

impl Render for GlanceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The window may have moved to another screen.
        self.density = window.scale_factor();
        let muted = cx.strata().palette().muted.hsla();
        let content = match &self.shown {
            Shown::Nothing => return div().into_any_element(),
            Shown::Waiting(waiting) => waiting.draw(self.density),
            Shown::Picture(picture) => picture.clone().into_any_element(),
            Shown::Document(document) if self.is_presenting(cx) => {
                document.clone().into_any_element()
            }
            Shown::Document(document) => {
                self.with_way_back(document.clone().into_any_element(), cx)
            }
            Shown::Table(table) => table.clone().into_any_element(),
            Shown::Prose(prose) => prose.clone().into_any_element(),
            Shown::Locked(locked) => locked.clone().into_any_element(),
            Shown::Office(office) => self.with_way_back(office.clone().into_any_element(), cx),
            Shown::Text(beginning) => page(beginning, &self.scroll, cx).into_any_element(),
            Shown::Folder(summary) => folder(summary, cx),
            Shown::Bytes(bytes) => {
                let width = self.room.width;
                bytes.update(cx, |bytes, cx| bytes.fit(width, cx));
                bytes.clone().into_any_element()
            }
            Shown::Icon {
                category,
                name,
                own,
                reason,
                bytes,
            } => frame()
                .child(portrait(*category, name, own.as_ref()))
                .children(reason.clone().map(|reason| {
                    let reason = div().px(space::MEDIUM).text_center().child(reason);
                    reason.text_size(text::SMALL).text_color(muted)
                }))
                .children(bytes.clone().map(|path| {
                    word_button("show-bytes", "Show its bytes", Room::Open).on_click(
                        cx.listener(move |view, _, _, cx| view.show_bytes(path.clone(), cx)),
                    )
                }))
                .into_any_element(),
        };
        div()
            .id("glance")
            .role(Role::Figure)
            .aria_label(self.label())
            .test_support()
            .relative()
            .w_full()
            .when(!matches!(self.shown, Shown::Folder(_)), |glance| {
                glance.h_full().child(measure(cx))
            })
            .child(content)
            .into_any_element()
    }
}

impl GlanceView {
    /// What it is, for those who cannot see it.
    pub(super) const fn label(&self) -> &'static str {
        match self.shown {
            Shown::Nothing => "No preview",
            Shown::Waiting(_) => "Loading the preview",
            Shown::Picture(_) => "Preview of the picture",
            Shown::Document(_) => "Preview of the document",
            Shown::Locked(_) => "Locked document",
            Shown::Office(_) => "Office document",
            Shown::Table(_) => "Table",
            Shown::Prose(_) => "Text of an office document",
            Shown::Text(_) => "Beginning of the text",
            Shown::Folder(_) => "What is in the folder",
            Shown::Bytes(_) => "Bytes of the file",
            Shown::Icon { .. } => "Icon of the file",
        }
    }
}

/// Remembers the room for the next picture.
fn measure(cx: &Context<GlanceView>) -> impl IntoElement + use<> {
    let this = cx.entity();
    let measure = move |bounds: Bounds<Pixels>, _: &mut Window, cx: &mut App| {
        this.update(cx, |view, _| view.room = bounds.size);
    };
    canvas(measure, |_, (), _, _| {}).absolute().size_full()
}

/// The icon of a program itself, or else that of files of its type.
fn portrait(category: Category, name: &SharedString, own: Option<&Arc<RenderImage>>) -> AnyElement {
    if let Some(own) = own {
        return img(Arc::clone(own)).size(OWN_ICON).into_any_element();
    }
    let icon = FileIcon::new(category).named(name.clone());
    icon.size(ICON).into_any_element()
}

fn frame() -> Div {
    div()
        .size_full()
        .overflow_hidden()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(space::SMALL)
}

/// Looks like a sheet of paper that goes on below.
fn page(beginning: &SharedString, scroll: &ScrollHandle, cx: &App) -> Div {
    let palette = cx.strata().palette();
    let lines = beginning.lines().map(|line| {
        // An empty one would have no height.
        let line = if line.is_empty() { " " } else { line };
        div().child(SharedString::from(line.to_owned()))
    });
    let is_empty = beginning.trim().is_empty();
    let sheet = frame()
        .rounded(radius::CONTROL)
        .border_1()
        .border_color(palette.hairline.hsla())
        .bg(palette.raised.hsla());
    if is_empty {
        let words = div()
            .text_size(text::SMALL)
            .child("There is no text in it.");
        return sheet.child(words.text_color(palette.muted.hsla()));
    }
    sheet.items_stretch().child(
        div()
            .id("beginning")
            .size_full()
            .p(space::SMALL)
            .overflow_scroll()
            .track_scroll(scroll)
            .whitespace_nowrap()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(text::SMALL)
            .children(lines),
    )
}

fn folder(summary: &Summary, cx: &App) -> AnyElement {
    let palette = cx.strata().palette();
    let row = |icon: AnyElement, words: &'static str, number: usize| {
        div()
            .h(cx.strata().density.row_height())
            .flex()
            .items_center()
            .gap(space::SMALL)
            .text_sm()
            .child(icon)
            .child(div().flex_1().child(words))
            .child(
                div()
                    .text_color(palette.muted.hsla())
                    .child(number.to_string()),
            )
    };
    let kinds = summary.kinds().map(|(kind, number)| {
        let icon = FileIcon::new(kind).into_any_element();
        row(icon, words(kind, number), number)
    });
    let kinds: Vec<_> = kinds.collect();
    let hidden = (summary.hidden > 0).then(|| {
        let icon = Icon::new(IconName::EyeOff).with_size(cx.strata().density.icon_size());
        let icon = icon.text_color(palette.muted.hsla()).into_any_element();
        row(icon, "Hidden", summary.hidden)
    });
    let is_empty = kinds.is_empty() && hidden.is_none();
    div()
        .flex()
        .flex_col()
        .children(kinds)
        .children(hidden)
        .when(is_empty, |list| {
            let words = div().text_sm().child("This folder is empty.");
            list.child(words.text_color(palette.muted.hsla()))
        })
        .into_any_element()
}

const fn words(kind: Category, number: usize) -> &'static str {
    let (one, many) = match kind {
        Category::Folder => ("Folder", "Folders"),
        Category::Image => ("Picture", "Pictures"),
        Category::Audio => ("Sound", "Sounds"),
        Category::Video => ("Video", "Videos"),
        Category::Document => ("Document", "Documents"),
        Category::Code => ("Code file", "Code files"),
        Category::Archive => ("Archive", "Archives"),
        Category::Other => ("Other file", "Other files"),
    };
    if number == 1 { one } else { many }
}
