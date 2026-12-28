//! The pictures of a page: the offer to load them, and what is known of each.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::text::TextViewState;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, ImageCacheError, RenderImage, Role, SharedString, div, px};
use onyx_editor::{Ground, PictureSource};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{Appearance, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::super::EditorView;
use crate::pictures::{self, Drawn};

/// Nothing while the picture is on its way.
type Drawing = Option<Result<Arc<RenderImage>, ImageCacheError>>;

impl EditorView {
    /// Offers to load the pictures from the web, while there are some and nobody has asked
    /// for them.
    pub(in super::super) fn offer_pictures(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let page = self.page.as_ref().filter(|_| self.is_page())?;
        let is_open = page.has_web_pictures && self.pictures.is_some();
        if !is_open || !pictures::may_be_offered(&self.path, cx) {
            return None;
        }
        let palette = cx.strata().palette();
        let load = word_button("load-pictures", "Load images", Room::Bar);
        let bar = div()
            .id("pictures-left-out")
            .role(Role::Status)
            .aria_label("Images from the web are not loaded")
            .test_support()
            .flex_none()
            .px(space::MEDIUM)
            .py(space::TIGHT)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .text_sm()
            .text_color(palette.muted.hsla())
            .child(Icon::new(IconName::Image).with_size(px(16.0)).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child("Images from the web are not loaded"),
            )
            .child(load.on_click(cx.listener(|view, _, _, cx| view.load_pictures(cx))));
        Some(bar.into_any_element())
    }

    pub(super) fn load_pictures(&mut self, cx: &mut Context<Self>) {
        pictures::want(self.path.clone(), cx);
        if let Some(page) = &mut self.page {
            page.view
                .update(cx, TextViewState::invalidate_inline_layout);
        }
        cx.notify();
    }

    /// Asked in every frame that has the picture in sight, so it never waits.
    pub(super) fn picture(&mut self, address: &SharedString, cx: &mut Context<Self>) -> Drawing {
        let ground = match cx.strata().palette().appearance {
            Appearance::Dark => Ground::Dark,
            Appearance::Light => Ground::Light,
        };
        let Some(page) = &mut self.page else {
            return Some(Err(missing()));
        };
        let themed = page.themed.instead_of(address, ground);
        let address = &themed.map_or_else(|| address.clone(), SharedString::from);
        match page.album.get(address) {
            Some(Drawn::Ready(image)) => return Some(Ok(Arc::clone(image))),
            Some(Drawn::Coming { .. }) => return None,
            Some(Drawn::Missing) => return Some(Err(missing())),
            None => {}
        }
        let Some(read) = self.pictures.clone() else {
            return Some(Err(missing()));
        };
        let Some(source) = PictureSource::parse(address, &self.path) else {
            page.album.put(address.clone(), Drawn::Missing);
            return Some(Err(missing()));
        };
        let is_free = match source {
            PictureSource::File(_) | PictureSource::Within(_) => true,
            PictureSource::Web(_) => pictures::are_wanted(&self.path, cx),
        };
        if !is_free {
            // Not noted, since the user may ask for it at any time.
            return Some(Err(missing()));
        }
        let (found, wanted) = (read(source, cx), address.clone());
        let reading = cx.spawn(async move |view, cx| {
            let found = found.await.map_or(Drawn::Missing, Drawn::Ready);
            let _ = view.update(cx, |view: &mut Self, cx| {
                if let Some(page) = &mut view.page {
                    page.album.put(wanted, found);
                    page.view
                        .update(cx, TextViewState::invalidate_inline_layout);
                }
                cx.notify();
            });
        });
        let coming = Drawn::Coming { _reading: reading };
        page.album.put(address.clone(), coming);
        None
    }
}

/// Shows the words of a picture in its place, so nobody reads this.
pub(super) fn missing() -> ImageCacheError {
    ImageCacheError::Asset("not loaded".into())
}
