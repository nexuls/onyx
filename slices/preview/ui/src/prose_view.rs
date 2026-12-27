//! [`ProseView`]: the text of Word and Writer as one long page, to read and to copy from
//! (PRV-12). Nothing can be changed here.
//!
//! The text comes as Markdown, which the Kit draws. So it looks like the Markdown pages of
//! the editor, and not like a sheet of paper. `LibreOffice` can show it as that.

use gpui_kit::component::text::TextViewState;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClipboardItem, Context, Entity, FocusHandle, Focusable, Pixels, WeakEntity, px,
};
use onyx_core::AbsPath;
use onyx_preview::{Pages, Prose};
use onyx_ui::page::{Space, with_end};

use self::find::Find;
use self::pictures::Album;
use crate::GlanceView;

mod bar;
mod find;
mod pictures;
mod render;
#[cfg(test)]
mod tests;

/// How far an arrow key moves the text.
const STEP: Pixels = px(48.0);

/// Lines that stay in sight when a screen is turned.
const OVERLAP: Pixels = px(48.0);

pub(crate) struct ProseView {
    path: AbsPath,
    /// Whether it can be shown as it would be printed.
    pages: Pages,
    prose: Prose,
    page: Entity<TextViewState>,
    end: Space,
    album: Album,
    find: Option<Find>,
    glance: WeakEntity<GlanceView>,
    focus: FocusHandle,
}

/// Bytes of a text for which the Kit needs so long that somebody would wonder.
const LONG: usize = 300_000;

/// How far the keys move the text.
#[derive(Clone, Copy, Debug)]
enum Move {
    By(Pixels),
    Screens(f32),
    ToStart,
    ToEnd,
}

impl Focusable for ProseView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ProseView {
    pub(crate) fn new(
        path: AbsPath,
        pages: Pages,
        prose: Prose,
        glance: WeakEntity<GlanceView>,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = with_end(prose.text().to_owned());
        let page = cx.new(|cx| TextViewState::markdown(&text, cx));
        cx.on_release(|view, cx| view.album.clear(cx)).detach();
        // It tells when a long text was read.
        cx.observe(&page, |_, _, cx| cx.notify()).detach();
        Self {
            path,
            pages,
            prose,
            page,
            end: Space::default(),
            album: Album::default(),
            find: None,
            glance,
            focus: cx.focus_handle(),
        }
    }

    pub(crate) const fn path(&self) -> &AbsPath {
        &self.path
    }

    /// The file has changed. The user stays where they are.
    pub(crate) fn renew(&mut self, pages: Pages, prose: Prose, cx: &mut Context<Self>) {
        self.pages = pages;
        let is_same = prose.text() == self.prose.text();
        self.prose = prose;
        // A picture may have changed although no word has.
        self.album.clear(cx);
        if is_same {
            self.page
                .update(cx, TextViewState::invalidate_inline_layout);
        } else {
            let text = with_end(self.prose.text().to_owned());
            self.page.update(cx, |page, cx| page.set_text(&text, cx));
            if let Some(find) = &mut self.find {
                find.is_outdated = true;
            }
        }
        cx.notify();
    }

    /// What there is to say while no text is in sight.
    fn note(&self, cx: &App) -> Option<&'static str> {
        if self.prose.text().is_empty() {
            Some("There is no text in it.")
        } else if self.prose.text().len() > LONG && self.page.read(cx).is_parsing() {
            Some("Preparing a long text…")
        } else {
            None
        }
    }

    fn scroll(&self, way: Move, cx: &mut Context<Self>) {
        self.page.update(cx, |page, cx| {
            let list = page.list_state();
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

    /// A text may come from anywhere, so it opens nothing but pages of the web.
    fn follow(&self, link: &str, cx: &mut Context<Self>) {
        if let Some(name) = link.strip_prefix('#') {
            self.go_to(name, cx);
        } else if is_web(link) {
            cx.open_url(link);
        } else {
            log::info!("a link was not followed: {link}");
        }
    }

    fn go_to(&self, name: &str, cx: &mut Context<Self>) {
        let Some(place) = self.prose.place(name) else {
            return;
        };
        self.page.update(cx, |page, cx| {
            let place = page.rendered_text().range_for_source(place);
            if let Some(place) = place
                && let Err(error) = page.reveal_range(place, cx)
            {
                log::info!("a place was not found: {error}");
            }
        });
    }

    fn copy(&self, cx: &mut Context<Self>) {
        let chosen = self.page.read(cx).selected_text();
        if !chosen.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(chosen));
        }
    }

    fn choose_all(&self, cx: &mut Context<Self>) {
        self.page.update(cx, TextViewState::select_all);
    }
}

fn is_web(link: &str) -> bool {
    let scheme = link.split_once(':').map(|(scheme, _)| scheme);
    scheme.is_some_and(|scheme| {
        ["http", "https", "mailto"]
            .iter()
            .any(|known| scheme.eq_ignore_ascii_case(known))
    })
}
