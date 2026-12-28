//! Follows the settings: how the text looks, and when it is saved by itself.

use std::time::Duration;

use gpui_kit::component::text::TextViewState;
use gpui_kit::{Context, Window};
use onyx_editor::{Autosave, Settings, Tidy, is_markdown, language, tidied};
use onyx_ui::{ActiveSettings as _, change_settings};

use super::{EditorView, MOST_COLORED, State};

/// Long enough that nobody waits for it between two words.
const PAUSE: Duration = Duration::from_millis(1500);

/// Text without colours, as the Kit calls it.
pub(super) const PLAIN: &str = "text";

impl EditorView {
    /// Shows the text as the settings say.
    pub(super) fn follow_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings: Settings = cx.settings();
        let path = self.path.clone();
        self.editor.update(cx, |editor, cx| {
            editor.set_soft_wrap(settings.wraps, window, cx);
            editor.set_line_number(settings.line_numbers, window, cx);
            if self.shows_colors != settings.colors {
                let text = editor.text();
                let language = (settings.colors && text.len() <= MOST_COLORED)
                    .then(|| language(&path, &text.to_string()))
                    .flatten();
                editor.set_highlighter(language.unwrap_or_else(|| PLAIN.into()), cx);
            }
        });
        self.shows_colors = settings.colors;
        // Pictures from the web may be wanted now.
        if let Some(page) = &mut self.page {
            page.view
                .update(cx, TextViewState::invalidate_inline_layout);
        }
        cx.notify();
    }

    /// Breaks long lines, or not, in every text.
    pub(super) fn toggle_wrap(cx: &mut Context<Self>) {
        change_settings::<Settings>(cx, |settings| settings.wraps = !settings.wraps);
    }

    /// Something was typed. Saves it soon, if the user wants that.
    pub(super) fn autosave_soon(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.autosaving = None;
        if cx.settings::<Settings>().autosave != Autosave::AfterPause || !self.may_autosave(cx) {
            return;
        }
        self.autosaving = Some(cx.spawn_in(window, async move |view, cx| {
            cx.background_executor().timer(PAUSE).await;
            // Fails when the tab has been closed, which asks before.
            let _ = view.update_in(cx, |view, window, cx| {
                if view.may_autosave(cx) {
                    // Without putting it in order: the space that was typed last is still
                    // wanted.
                    view.write(false, window, cx).detach();
                }
            });
        }));
    }

    /// The keys have gone somewhere else.
    pub(super) fn autosave_on_leaving(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if cx.settings::<Settings>().autosave == Autosave::OnLeaving && self.may_autosave(cx) {
            self.save(window, cx).detach();
        }
    }

    /// Whatever a notice is about, the user decides and not a clock.
    fn may_autosave(&self, cx: &Context<Self>) -> bool {
        matches!(self.state, State::Open(_)) && self.notice.is_none() && self.is_changed(cx)
    }

    /// Puts the text in order before it is saved, in one step that can be undone.
    pub(super) fn tidy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings: Settings = cx.settings();
        let tidy = Tidy {
            // Two spaces at the end of a line of Markdown are a line break.
            trims: settings.trims && !is_markdown(&self.path),
            ends_last_line: settings.ends_last_line,
        };
        if tidy == Tidy::default() || !matches!(self.state, State::Open(_)) {
            return;
        }
        self.editor.update(cx, |editor, cx| {
            let Some((place, new)) = tidied(&editor.text().to_string(), tidy) else {
                return;
            };
            let chosen = editor.selected_range();
            let (position, scroll) = (editor.cursor_position(), chosen.is_empty());
            editor.set_selected_range(place, cx);
            editor.replace(new, window, cx);
            if scroll {
                // The column may lie in what was taken away, and then the end is next.
                editor.set_cursor_position(position, window, cx);
            }
        });
    }
}
