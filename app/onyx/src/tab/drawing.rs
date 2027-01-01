//! Draws whatever is in a tab, and gives it the keys.

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, FocusHandle, Focusable, Render, Window};

use super::{TabView, player};

impl Focusable for TabView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self {
            Self::Folder(view) => view.focus_handle(cx),
            Self::File { view, .. } => view.focus_handle(cx),
            Self::Viewer { view, .. } => view.focus_handle(cx),
            Self::Player { view, .. } => view.focus_handle(cx),
            Self::Archive { view, .. } => view.focus_handle(cx),
            Self::Web { view, .. } => view.focus_handle(cx),
            Self::Terminal(view) => view.focus_handle(cx),
            Self::Start(view) => view.focus_handle(cx),
            Self::Visit(view) => view.focus_handle(cx),
            Self::Repository(view) => view.focus_handle(cx),
            Self::Insight(view) => view.focus_handle(cx),
            Self::Usage { view, .. } => view.focus_handle(cx),
            Self::History(view) => view.focus_handle(cx),
            Self::Changes { view, .. } => view.focus_handle(cx),
        }
    }
}

impl Render for TabView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self {
            Self::Folder(view) => view.clone().into_any_element(),
            Self::File { view, .. } => view.clone().into_any_element(),
            Self::Viewer { view, .. } => view.clone().into_any_element(),
            Self::Player { view, .. } => player(view, cx),
            Self::Archive { view, .. } => view.clone().into_any_element(),
            Self::Web { view, .. } => view.clone().into_any_element(),
            Self::Terminal(view) => view.clone().into_any_element(),
            Self::Start(view) => view.clone().into_any_element(),
            Self::Visit(view) => view.clone().into_any_element(),
            Self::Repository(view) => view.clone().into_any_element(),
            Self::Insight(view) => view.clone().into_any_element(),
            Self::Usage { view, .. } => view.clone().into_any_element(),
            Self::History(view) => view.clone().into_any_element(),
            Self::Changes { view, .. } => view.clone().into_any_element(),
        }
    }
}
