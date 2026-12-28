//! [`Page`]: a Markdown text as it is meant to be read (PRV-05).
//!
//! It is drawn from the text in the editor, so what was typed and not saved is in it too.

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::base::{TestSupportExt as _, TextView};
use gpui_kit::component::text::{
    FrontmatterPlugin, MarkdownExtensions, TaskToggleEvent, TextViewState,
};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, Hsla, ImageSource, Pixels, Role, SharedString, Subscription,
    Window, div, px,
};
use onyx_editor::{Link, MarkdownSide, Settings, ThemedPictures, find_heading, is_markdown};
use onyx_ui::page::{Space, bright, column, style, with_end};
use onyx_ui::{ActiveSettings as _, ActiveStrata as _, ToHsla as _};

use super::{EditorEvent, EditorView, State};
use crate::pictures::Album;
use marks::Marks;

/// Lines that stay in sight when a page is turned with the keys.
const OVERLAP: Pixels = px(48.0);

mod marks;
mod pictures;
#[cfg(test)]
mod tests;

pub(super) struct Page {
    pub(super) view: Entity<TextViewState>,
    pub(super) side: Side,
    marks: Marks,
    end: Space,
    has_web_pictures: bool,
    /// Words in italics, and the colour they were last given.
    italics: (Vec<Range<usize>>, Option<Hsla>),
    album: Album,
    themed: ThemedPictures,
    _release: Subscription,
}

/// What of a Markdown file is on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    /// As it is meant to be read.
    Page,
    /// As it is written, to change it.
    Source,
}

/// How far the keys move a page.
#[derive(Clone, Copy, Debug)]
pub(super) enum Move {
    By(Pixels),
    Screens(f32),
    ToStart,
    ToEnd,
}

impl Page {
    /// `None` if the file is no Markdown.
    pub(super) fn of(view: &EditorView, cx: &mut Context<EditorView>) -> Option<Self> {
        if !is_markdown(&view.path) {
            return None;
        }
        let text = cx.new(|cx| TextViewState::markdown("", cx));
        let release = cx.on_release(|view, cx| {
            if let Some(page) = &mut view.page {
                page.album.clear(cx);
            }
        });
        Some(Self {
            view: text,
            side: match cx.settings::<Settings>().markdown {
                MarkdownSide::Page => Side::Page,
                MarkdownSide::Source => Side::Source,
            },
            marks: Marks::default(),
            end: Space::default(),
            has_web_pictures: false,
            italics: (Vec::new(), None),
            album: Album::default(),
            themed: ThemedPictures::default(),
            _release: release,
        })
    }
}

impl EditorView {
    /// Whether the text is shown as a page, and not to be changed.
    #[must_use]
    pub fn is_page(&self) -> bool {
        let page = self.page.as_ref();
        page.is_some_and(|page| page.side == Side::Page) && matches!(self.state, State::Open(_))
    }

    /// Shows the text as it is written.
    pub fn show_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.turn_to(Side::Source, window, cx);
    }

    /// Turns between the page and its source. Nothing happens to other texts.
    pub(super) fn turn_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let side = if self.is_page() {
            Side::Source
        } else {
            Side::Page
        };
        self.turn_to(side, window, cx);
    }

    fn turn_to(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        let had_keys = self.focus.contains_focused(window, cx);
        let Some(page) = &mut self.page else {
            return;
        };
        page.side = side;
        self.fill_page(cx);
        if had_keys {
            window.focus(&gpui_kit::Focusable::focus_handle(self, cx), cx);
        }
        cx.notify();
    }

    /// Draws the page again, if it can be seen.
    pub(super) fn fill_page(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.page.as_mut().filter(|page| page.side == Side::Page) else {
            return;
        };
        let text = self.editor.read(cx).text().to_string();
        page.themed = ThemedPictures::find(&text);
        let text = with_end(text);
        page.view.update(cx, |view, cx| view.set_text(&text, cx));
    }

    /// Takes over what was found while the Kit read the text.
    fn note_marks(&mut self, cx: &mut Context<Self>) {
        let Some(page) = &mut self.page else {
            return;
        };
        if let Some(found) = page.marks.take() {
            page.has_web_pictures = found.has_web_pictures();
            page.italics = (found.italics, None);
            cx.notify();
        }
    }

    /// Gives the words in italics their colour, if the text or the theme has changed.
    pub(super) fn paint_italics(&mut self, cx: &mut Context<Self>) {
        let color = cx.strata().palette().text.hsla();
        let Some(page) = &mut self.page else {
            return;
        };
        let (italics, painted) = &mut page.italics;
        if painted.replace(color) == Some(color) {
            return;
        }
        page.view.update(cx, |view, cx| {
            let text = view.rendered_text();
            let source = text.source();
            // What was found may belong to a text that was replaced meanwhile.
            let fits = |place: &&Range<usize>| {
                let words = source.get((*place).clone());
                words.is_some_and(|words| words.starts_with(['*', '_']))
            };
            let places = italics.iter().filter(fits);
            let places = places.filter_map(|place| text.range_for_source(place.clone()));
            let bright = places.map(|place| bright(place, color));
            if let Err(error) = view.set_range_highlights(bright, cx) {
                log::info!("words in italics have no colour: {error}");
            }
        });
    }

    /// Scrolls the page.
    pub(super) fn move_page(&self, way: Move, cx: &mut Context<Self>) {
        let Some(page) = &self.page else {
            return;
        };
        page.view.update(cx, |view, cx| {
            let list = view.list_state();
            match way {
                Move::By(distance) => list.scroll_by(distance),
                Move::Screens(count) => {
                    let screen = list.viewport_bounds().size.height - OVERLAP;
                    list.scroll_by(screen.max(px(0.0)) * count);
                }
                Move::ToStart => list.scroll_to(gpui_kit::ListOffset::default()),
                Move::ToEnd => list.scroll_to_end(),
            }
            cx.notify();
        });
    }

    pub(super) fn draw_page(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let page = self.page.as_ref().filter(|_| self.is_page())?;
        let (images, links, tasks) = (cx.weak_entity(), cx.weak_entity(), cx.weak_entity());
        let text = TextView::new(&page.view)
            .scrollable(true)
            .selectable(true)
            .style(style(cx))
            .markdown_extensions(
                MarkdownExtensions::default()
                    .frontmatter()
                    .plugin(FrontmatterPlugin::new())
                    .plugin(page.end.clone())
                    .plugin(page.marks.clone()),
            )
            .link_tooltip(|address, window, cx| Tooltip::new(address.clone()).build(window, cx))
            .image_source(move |address| {
                let (view, address) = (images.clone(), SharedString::from(address.to_string()));
                ImageSource::Custom(Arc::new(move |_, cx| {
                    let drawn = view.update(cx, |view, cx| view.picture(&address, cx));
                    drawn.unwrap_or_else(|_| Some(Err(pictures::missing())))
                }))
            })
            .on_link_click(move |target, _, _, cx| {
                // Fails only when the text was closed.
                let _ = links.update(cx, |view, cx| view.follow_link(target, cx));
            })
            .on_task_toggle(move |event, window, cx| {
                let _ = tasks.update(cx, |view, cx| view.tick(event, window, cx));
            });
        let (marks, editor) = (page.marks.clone(), cx.weak_entity());
        let laid = move |view: &Entity<TextViewState>, cx: &mut App| {
            if marks.is_new() && !view.read(cx).is_parsing() {
                let editor = editor.clone();
                // Fails only when the text was closed.
                cx.defer(move |cx| drop(editor.update(cx, Self::note_marks)));
            }
        };
        let text = column(text, page.view.clone(), page.end.clone(), laid, cx);
        let page = div()
            .id("page")
            .role(Role::Document)
            .aria_label("Page")
            .test_support()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(text);
        Some(page.into_any_element())
    }

    fn follow_link(&self, target: &str, cx: &mut Context<Self>) {
        match Link::parse(target, &self.path) {
            Some(Link::Heading(name)) => self.reveal(&name, cx),
            Some(link) => cx.emit(EditorEvent::LinkWanted(link)),
            None => log::info!("a link was not followed: {target}"),
        }
    }

    fn reveal(&self, heading: &str, cx: &mut Context<Self>) {
        let Some(page) = &self.page else {
            return;
        };
        page.view.update(cx, |view, cx| {
            let text = view.rendered_text();
            let place = find_heading(text.source(), heading);
            if let Some(place) = place.and_then(|place| text.range_for_source(place))
                && let Err(error) = view.reveal_range(place, cx)
            {
                log::info!("a heading was not found: {error}");
            }
        });
    }

    /// Writes into the text that a task is done, or not. It is saved like any other change.
    fn tick(&mut self, event: &TaskToggleEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mark = if event.checked() { "[x]" } else { "[ ]" };
        let place = event.marker_range();
        self.editor.update(cx, |editor, cx| {
            let text = editor.text().to_string();
            // The page may be a moment behind the text.
            if matches!(text.get(place.clone()), Some("[ ]" | "[x]" | "[X]")) {
                editor.set_selected_range(place, cx);
                editor.replace(mark, window, cx);
            }
        });
        self.note_change(cx);
    }
}
