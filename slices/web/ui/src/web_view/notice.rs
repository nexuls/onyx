//! [`Notice`]: something that happened with the page and that the user has to know.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Role, SharedString, div, px};
use onyx_core::AbsPath;
use onyx_ui::components::{Room, icon_button, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{WebEvent, WebView};

/// More names than this would only fill the row.
const MOST_NAMES: usize = 3;

/// Only one at a time: the latest matters.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Notice {
    /// A page of this computer wanted files that it may not have.
    Kept(Vec<String>),
    /// A file is on its way.
    Saving(String),
    Saved(AbsPath),
    NotSaved(String),
    /// A link leads to another program.
    Program(String),
}

impl Notice {
    /// Adds a file to those that were kept from the page.
    pub(super) fn keep(notice: &mut Option<Self>, file: String) {
        if let Some(Self::Kept(files)) = notice {
            if !files.contains(&file) {
                files.push(file);
            }
        } else {
            *notice = Some(Self::Kept(vec![file]));
        }
    }

    fn words(&self) -> SharedString {
        match self {
            Self::Kept(files) => {
                let names = files[..files.len().min(MOST_NAMES)].join(", ");
                let others = match files.len().saturating_sub(MOST_NAMES) {
                    0 => String::new(),
                    others => format!(" and {others} more"),
                };
                format!(
                    "Onyx kept files from this page that are hidden or outside its folder: {names}{others}."
                )
            }
            Self::Saving(name) => format!("Downloading {name}"),
            Self::Saved(file) => {
                let name = file.name().map(|name| name.display().to_string());
                format!("Downloaded {}.", name.unwrap_or_default())
            }
            Self::NotSaved(why) => format!("The file was not downloaded: {why}."),
            Self::Program(address) => {
                let scheme = address.split(':').next().unwrap_or_default();
                format!("This link opens another program ({scheme}).")
            }
        }
        .into()
    }
}

impl WebView {
    pub(super) fn notice(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let notice = self.notice.as_ref()?;
        let palette = cx.strata().palette();
        let words = notice.words();
        let (icon, color) = match notice {
            Notice::NotSaved(_) => (IconName::TriangleAlert, palette.danger),
            Notice::Kept(_) => (IconName::Shield, palette.muted),
            Notice::Saving(_) | Notice::Saved(_) => (IconName::Download, palette.accent),
            Notice::Program(_) => (IconName::ExternalLink, palette.muted),
        };
        let button = match notice {
            Notice::Saved(file) => {
                let file = file.clone();
                let show = word_button("show-file", "Show in folder", Room::Row);
                Some(show.on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(WebEvent::FolderWanted(file.clone()));
                })))
            }
            Notice::Program(address) => {
                let address = address.clone();
                let open = word_button("open-program", "Open", Room::Row);
                Some(open.on_click(cx.listener(move |view, _, _, cx| {
                    cx.open_url(&address);
                    view.notice = None;
                    cx.notify();
                })))
            }
            Notice::Kept(_) | Notice::Saving(_) | Notice::NotSaved(_) => None,
        };
        let close = icon_button("close-notice", IconName::X, Room::Row)
            .accessibility_label("Close")
            .tooltip("Close")
            .on_click(cx.listener(|view, _, _, cx| {
                view.notice = None;
                cx.notify();
            }));
        Some(
            div()
                .id("page-notice")
                .role(Role::Status)
                .aria_label(words.clone())
                .test_support()
                .flex_none()
                .px(space::MEDIUM)
                .py(space::TIGHT)
                .flex()
                .items_center()
                .gap(space::SMALL)
                .border_b_1()
                .border_color(palette.hairline.hsla())
                .bg(palette.raised.hsla())
                .text_sm()
                .child(
                    Icon::new(icon)
                        .with_size(px(16.0))
                        .flex_none()
                        .text_color(color.hsla()),
                )
                .child(div().flex_1().min_w_0().child(words))
                .children(button)
                .child(close),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_files_are_told_once_and_not_all() {
        let mut notice = None;
        for file in [".env", ".env", "a", "b", "c", "d"] {
            Notice::keep(&mut notice, file.into());
        }
        let words = notice.unwrap().words();
        assert!(words.ends_with(".env, a, b and 2 more."), "{words}");
    }
}
