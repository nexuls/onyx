//! [`OfficeView`]: an office document whose pages are not made yet (PRV-12, PRV-15).
//!
//! It shows the small picture that the document brings along. `LibreOffice` makes the pages
//! when somebody asks for them, or at once where the document was opened to be read. That
//! takes seconds, so it says so and can be stopped.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, ObjectFit, Pixels, RenderImage, Role, SharedString, Task,
    WeakEntity, Window, div, img, px, relative,
};
use onyx_core::{AbsPath, Category};
use onyx_preview::{Document, Pages, PreviewError, Side};
use onyx_ui::components::{FileIcon, Room, word_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::glance_view::sentence;
use crate::maker::to_image;
use crate::{GlanceView, ThumbnailModel, ViewerTool};

/// Stored pictures are rarely larger, and larger ones say no more.
const SIDE: u16 = 512;

const ICON: Pixels = px(72.0);

/// Who asks `LibreOffice` for the pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Making {
    /// The user does, with a button.
    #[default]
    WhenAsked,
    /// Nobody needs to.
    AtOnce,
}

pub(crate) struct OfficeView {
    path: AbsPath,
    glance: WeakEntity<GlanceView>,
    /// Lets another app open it.
    elsewhere: Option<Rc<ViewerTool>>,
    picture: Option<Arc<RenderImage>>,
    progress: Progress,
    _picture: Task<()>,
}

enum Progress {
    Offered,
    /// Dropping it ends `LibreOffice`.
    Making {
        _opening: Task<()>,
    },
    Failed(SharedString),
    NoProgram,
}

impl OfficeView {
    pub(crate) fn new(
        path: AbsPath,
        pages: Pages,
        making: Making,
        glance: &GlanceView,
        shown_by: WeakEntity<GlanceView>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self {
            _picture: Self::read_picture(path.clone(), glance.pictures(), cx),
            path,
            glance: shown_by,
            elsewhere: glance.elsewhere(),
            picture: None,
            progress: match pages {
                Pages::Kept | Pages::ToMake => Progress::Offered,
                Pages::NoProgram => Progress::NoProgram,
            },
        };
        if making == Making::AtOnce && pages != Pages::NoProgram {
            view.make(cx);
        }
        view
    }

    /// Whether it waits for `LibreOffice`.
    pub(crate) const fn is_busy(&self) -> bool {
        matches!(self.progress, Progress::Making { .. })
    }

    fn read_picture(
        path: AbsPath,
        pictures: Option<Entity<ThumbnailModel>>,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let answer = pictures
            .and_then(|pictures| pictures.update(cx, |model, _| model.read(path, Side::new(SIDE))));
        cx.spawn(async move |view, cx| {
            let Some(answer) = answer else { return };
            // Many documents have none.
            let Ok(Ok(decoded)) = answer.recv().await else {
                return;
            };
            let _ = view.update(cx, |view: &mut Self, cx| {
                view.picture = to_image(decoded.picture);
                cx.notify();
            });
        })
    }

    fn make(&mut self, cx: &mut Context<Self>) {
        let answer = Document::open(self.path.clone(), String::new());
        let opening = cx.spawn(async move |view, cx| {
            let progress = match answer.recv().await {
                Ok(Ok(document)) => {
                    let whose =
                        |view: &Self, _: &gpui_kit::App| (view.path.clone(), view.glance.clone());
                    let Ok((path, glance)) = view.read_with(cx, whose) else {
                        return;
                    };
                    let _ = glance.update(cx, |glance, cx| {
                        glance.show_document(path, String::new(), document, cx);
                    });
                    return;
                }
                // It was there a moment ago.
                Ok(Err(PreviewError::NoOffice)) => Progress::NoProgram,
                Ok(Err(error)) => Progress::Failed(sentence(&error.to_string())),
                Err(_) => Progress::Failed("The document did not open.".into()),
            };
            let _ = view.update(cx, |view, cx| {
                view.progress = progress;
                cx.notify();
            });
        });
        self.progress = Progress::Making { _opening: opening };
        cx.notify();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.progress = Progress::Offered;
        cx.notify();
    }

    /// The first page as the document has it, or its icon.
    fn front(&self) -> AnyElement {
        let Some(picture) = &self.picture else {
            let name = self.path.name().map(|name| name.display().to_string());
            let icon = FileIcon::new(Category::Document).named(name.unwrap_or_default().into());
            return icon.size(ICON).into_any_element();
        };
        let size = picture.size(0);
        #[allow(clippy::cast_precision_loss, reason = "these pictures are small")]
        let ratio = size.width.0 as f32 / size.height.0.max(1) as f32;
        // By itself a picture that is made narrower keeps its height, with empty edges.
        div()
            .w_full()
            .max_w(px(SIDE.into()))
            .max_h(relative(0.6))
            .aspect_ratio(ratio)
            .child(
                img(picture.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element()
    }

    /// What goes on, if there is something to say.
    fn state(&self) -> Option<SharedString> {
        match &self.progress {
            Progress::Offered => None,
            Progress::Making { .. } => Some("LibreOffice is making the pages…".into()),
            Progress::Failed(reason) => Some(reason.clone()),
            Progress::NoProgram => {
                Some("Install LibreOffice to see the pages of this document here.".into())
            }
        }
    }

    fn buttons(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let make = |words| {
            word_button("make-pages", words, Room::Open)
                .on_click(cx.listener(|view, _, _, cx| view.make(cx)))
                .into_any_element()
        };
        let elsewhere = || {
            self.elsewhere.clone().map(|tool| {
                word_button("elsewhere", tool.words, Room::Open)
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(tool.action.boxed_clone(), cx);
                    })
                    .into_any_element()
            })
        };
        match &self.progress {
            Progress::Offered => vec![make("Show its pages")],
            Progress::Making { .. } => vec![
                word_button("stop-making", "Stop", Room::Open)
                    .ghost()
                    .on_click(cx.listener(|view, _, _, cx| view.stop(cx)))
                    .into_any_element(),
            ],
            Progress::Failed(_) => [make("Try again")].into_iter().chain(elsewhere()).collect(),
            Progress::NoProgram => elsewhere().into_iter().collect(),
        }
    }
}

impl Render for OfficeView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let is_wrong = matches!(self.progress, Progress::Failed(_));
        let state = self.state().map(|state| {
            div()
                .id("office")
                .role(if is_wrong { Role::Alert } else { Role::Status })
                .aria_label(state.clone())
                .test_support()
                .max_w_full()
                .flex()
                .items_center()
                .gap(space::SMALL)
                .text_center()
                .text_size(text::SMALL)
                .text_color(
                    if is_wrong {
                        palette.danger
                    } else {
                        palette.muted
                    }
                    .hsla(),
                )
                .when(self.is_busy(), |line| line.child(Spinner::new().small()))
                // Long lines are broken in a narrow sidebar.
                .child(div().min_w_0().child(state))
        });
        div()
            .size_full()
            .overflow_hidden()
            .p(space::MEDIUM)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(space::MEDIUM)
            .child(self.front())
            .children(state)
            .child(div().flex().gap(space::SMALL).children(self.buttons(cx)))
    }
}
