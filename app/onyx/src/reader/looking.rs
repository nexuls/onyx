//! Finds out what a file needs, and begins to open that.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Window};
use onyx_core::{AbsPath, Category};
use onyx_editor_ui::EditorView;

use super::coming::Next;
use super::{Around, Reader, open_text};
use crate::own_app::View;

impl Reader {
    /// Finds out what the file needs.
    pub(super) fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, category)) = self.file.clone() else {
            return;
        };
        let is_unknown = match category {
            // For films and music only the disk knows whether there is a program.
            Category::Document
            | Category::Code
            | Category::Other
            | Category::Audio
            | Category::Video
            | Category::Archive => true,
            Category::Folder | Category::Image => false,
        };
        if !is_unknown || self.in_tab {
            self.look_at(path, category, window, cx);
            return;
        }
        let is_there = |text: &Entity<EditorView>| *text.read(cx).path() == path;
        if self.text().is_some_and(is_there) {
            // It follows its file by itself.
            self.coming = None;
            return;
        }
        if self.has_film(&path, cx) || self.has_archive(&path, window, cx) {
            self.coming = None;
            return;
        }
        let looked = path.clone();
        // Some PDFs have nothing but letters in them.
        let view = cx.background_spawn(async move { View::of(&looked) });
        let looking = cx.spawn_in(window, async move |reader, cx| {
            let view = view.await;
            // Fails when the folder was closed.
            let _ = reader.update_in(cx, |reader, window, cx| {
                let files = reader.files.upgrade();
                let around = reader.around;
                reader.in_tab = files.is_some_and(|files| match around {
                    Around::Files => files.read(cx).has_open(&path, cx),
                    // A card is opened to see the film now.
                    Around::Card => files.read(cx).has_text(&path, cx),
                });
                match view {
                    Some(View::Text) if !reader.in_tab => reader.read(path, window, cx),
                    Some(View::Film) if !reader.in_tab => reader.play(path, window, cx),
                    Some(View::Archive) => reader.look_inside(path, window, cx),
                    Some(View::Text | View::Film | View::Picture | View::Page) | None => {
                        reader.look_at(path, category, window, cx);
                    }
                }
            });
        });
        self.coming = Some(Next::Unknown { _looking: looking });
    }

    /// Opens a text to change it.
    fn read(&mut self, path: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        let view = open_text(path, window, cx);
        let around = self.around;
        view.update(cx, |view, _| match around {
            Around::Files => view.stand_beside(),
            Around::Card => view.stand_on_card(),
        });
        let seen = cx.observe_in(&view, window, |reader, view, window, cx| {
            if view.read(cx).is_settled() {
                reader.arrive(window, cx);
            }
        });
        self.coming = Some(Next::Text { view, _seen: seen });
    }

    /// Only looks at a file.
    pub(super) fn look_at(
        &mut self,
        path: AbsPath,
        category: Category,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let seen = cx.observe_in(&self.glance, window, |reader, glance, window, cx| {
            if glance.read(cx).is_settled(cx) {
                reader.arrive(window, cx);
            }
        });
        self.glance
            .update(cx, |glance, cx| glance.show(path, category, cx));
        self.coming = Some(Next::Glance { _seen: seen });
    }
}
