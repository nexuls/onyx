//! Folders that the typed path may lead to, in a list below it.
//!
//! A folder is read once and kept while names in it are typed. A thread of its
//! own reads it, because a drive that is gone may never answer.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, MouseButton, Role, SharedString, Task, Window, deferred, div, px};
use onyx_browse::{Unfinished, folders_in};
use onyx_core::{AbsPath, EntryName};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{PathBar, PathBarEvent};

/// More are not worth reading. Another letter finds them sooner.
const MOST: usize = 8;

/// What is offered at the moment.
#[derive(Default)]
pub(super) struct Suggestions {
    /// The folder that was read last, and the folders in it.
    known: Option<(AbsPath, Rc<[String]>)>,
    typed: Option<Unfinished>,
    names: Vec<SharedString>,
    /// The one that Enter would open.
    marked: Option<usize>,
    /// Reads a folder. Dropping it gives up.
    reading: Option<Task<()>>,
}

impl Suggestions {
    /// Where the marked suggestion leads.
    pub(super) fn marked_folder(&self) -> Option<AbsPath> {
        self.folder(self.marked?)
    }

    fn folder(&self, position: usize) -> Option<AbsPath> {
        let name = EntryName::parse(self.names.get(position)?.as_str()).ok()?;
        Some(self.typed.as_ref()?.folder.join(&name))
    }

    /// Offers what fits to the typed text. Returns the folder to read if that is
    /// not known yet.
    fn follow(&mut self, typed: Option<Unfinished>) -> Option<AbsPath> {
        self.marked = None;
        self.names.clear();
        self.typed = typed;
        let typed = self.typed.as_ref()?;
        match &self.known {
            Some((folder, names)) if *folder == typed.folder => {
                let found = typed.matches(names).take(MOST);
                self.names = found.map(|name| name.clone().into()).collect();
                None
            }
            _ => Some(typed.folder.clone()),
        }
    }
}

impl PathBar {
    /// Offers folders for the text in the field.
    pub(super) fn suggest(&mut self, cx: &mut Context<Self>) {
        let Some(field) = &mut self.field else {
            return;
        };
        let text = field.input.read(cx).value();
        let typed = Unfinished::parse(&text, &self.folder, self.home.as_ref());
        if let Some(folder) = field.suggestions.follow(typed) {
            field.suggestions.reading = read(folder, cx);
        }
        cx.notify();
    }

    /// Marks the suggestion `by` places further on. Beyond the ends nothing is
    /// marked, so that Enter takes the text again.
    pub(super) fn mark(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(field) = &mut self.field else {
            return;
        };
        let offered = &mut field.suggestions;
        if offered.names.is_empty() {
            return cx.propagate();
        }
        let next = match offered.marked {
            Some(marked) => marked.checked_add_signed(by),
            None if by > 0 => Some(0),
            None => Some(offered.names.len() - 1),
        };
        offered.marked = next.filter(|next| *next < offered.names.len());
        cx.notify();
    }

    /// Puts the marked suggestion into the text, or the first one.
    pub(super) fn take(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = &mut self.field else {
            return;
        };
        let offered = &field.suggestions;
        let name = offered.names.get(offered.marked.unwrap_or(0));
        let Some((name, typed)) = name.zip(offered.typed.as_ref()) else {
            return cx.propagate();
        };
        let text = typed.finish(name);
        field.input.update(cx, |input, cx| {
            input.set_value(text, window, cx);
        });
        // What lies in it comes next.
        self.suggest(cx);
    }

    pub(super) fn draw_suggestions(
        offered: &Suggestions,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if offered.names.is_empty() {
            return None;
        }
        let palette = cx.strata().palette();
        let rows = offered.names.iter().enumerate().map(|(position, name)| {
            let marked = offered.marked == Some(position);
            let folder = offered.folder(position);
            div()
                .id(("suggestion", position))
                .role(Role::ListBoxOption)
                .aria_label(name.clone())
                .aria_selected(marked)
                .h(px(26.0))
                .px(space::SMALL)
                .flex()
                .items_center()
                .gap(space::SMALL)
                .rounded(radius::CONTROL)
                .cursor_pointer()
                .map(|row| {
                    if marked {
                        row.bg(palette.selection.hsla())
                    } else {
                        row.hover(|row| row.bg(palette.hover.hsla()))
                    }
                })
                // Before the field loses the focus, which would close the list.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |_, _, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        if let Some(folder) = folder.clone() {
                            cx.emit(PathBarEvent::Chosen(folder));
                        }
                    }),
                )
                .child(Icon::new(IconName::Folder).with_size(px(14.0)))
                .child(div().min_w_0().truncate().child(name.clone()))
                .test_support()
        });
        let list = div()
            .id("suggestions")
            .role(Role::ListBox)
            .aria_label("Suggestions")
            .absolute()
            .top_full()
            .left_0()
            .w_full()
            .min_w(px(200.0))
            .mt(space::TIGHT)
            .p(space::TIGHT)
            .flex()
            .flex_col()
            .rounded(radius::PANEL)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.float.hsla())
            .shadow_md()
            .text_sm()
            .text_color(palette.text.hsla())
            // Nothing below it hears the mouse.
            .occlude()
            .children(rows.collect::<Vec<_>>());
        Some(deferred(list).with_priority(1))
    }
}

/// Reads a folder elsewhere, and then offers what is in it.
fn read(folder: AbsPath, cx: &Context<PathBar>) -> Option<Task<()>> {
    let (sender, answer) = async_channel::bounded(1);
    let thread = std::thread::Builder::new().name("path suggestions".into());
    let started = thread.spawn(move || {
        let names = folders_in(&folder, || !sender.is_closed());
        // Fails when something else was typed meanwhile.
        let _ = sender.send_blocking((folder, names));
    });
    if let Err(error) = started {
        log::warn!("no suggestions for the path: {error}");
        return None;
    }
    Some(cx.spawn(async move |bar, cx| {
        let Ok((folder, names)) = answer.recv().await else {
            return;
        };
        // Fails when the tab has closed.
        let _ = bar.update(cx, |bar, cx| {
            if let Some(field) = &mut bar.field {
                field.suggestions.known = Some((folder, names.into()));
                bar.suggest(cx);
            }
        });
    }))
}

#[cfg(test)]
impl PathBar {
    pub(crate) fn typed(&self, cx: &gpui_kit::App) -> Option<SharedString> {
        Some(self.field.as_ref()?.input.read(cx).value())
    }

    pub(crate) fn offered(&self) -> Vec<SharedString> {
        let field = self.field.as_ref();
        field.map_or_else(Vec::new, |field| field.suggestions.names.clone())
    }
}
